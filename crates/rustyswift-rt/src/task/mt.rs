//! The threaded executor (`--threads N`, `[async] threads = N`): built only with the runtime's
//! `mt` feature, where it replaces the single-threaded one under the same names
//! (docs/design/proposals/multithreaded-concurrency.md §5.1). `std` only, no `unsafe`.
//!
//! **Workers.** [`block_on_threads`] runs `main` on the calling thread, worker 0, and starts
//! `N - 1` more workers. Every worker runs ready tasks until `main` returns; then the process
//! exits without finishing (or dropping) the tasks that are left, as a Swift process does.
//!
//! **Where a task runs** (§4). A task whose future is `Send` goes to the shared queue, and any
//! worker may poll it (one worker at a time; it can move between workers at each suspension). A
//! task whose future is not `Send` (it holds an `Rc`: a class object, an actor, a closure, a
//! stream) stays on the worker that started it, in that worker's local queue, as
//! `tokio::task::spawn_local` does. The choice is made by the runtime, per spawned future, through
//! specialization on `Send` (`Place`), when the program is compiled (monomorphized); so it also
//! holds in a generic function. (The autoref-specialization probe of §4 cannot see whether an
//! `async` block is `Send` in the body that defines it: its captured types are only known once
//! that body is type-checked.)
//!
//! **Order.** Every queue entry gets a ticket when it is queued; a worker runs the oldest of the
//! front of its local queue and the front of the shared queue. With one worker this is exactly the
//! single-threaded executor's FIFO order, and its timers also fire one at a time, in
//! `(deadline, registration order)` order, when nothing is ready: `--threads 1` prints what the
//! default executor prints. With more workers, tasks run in parallel and their interleaving is
//! up to the machine, as in Swift.
//!
//! **Timers.** One heap for the whole executor. An idle worker waits until the earliest
//! deadline (or until it is woken) and then fires that timer.
//!
//! **Deadlock.** When every worker is idle, nothing is queued and no timer is pending while
//! `main` is unfinished, nothing can resume it: the program traps, as the default executor does.
//!
//! **Traps.** A trap (a panic) in a task on another worker ends the whole process with the
//! status a trap on the main thread has (101), after the panic message is printed.
//!
//! **Actors** (stage 4, `actor.rs`): each actor, and each global actor but `MainActor`, has an
//! [`ActorQueue`]; [`isolated`] and [`enter`] give its code one job at a time on any worker,
//! reentrant at suspension points. `MainActor` code runs on the main thread ([`hop_main`]).
//!
//! **Global variables** are one plain `static` of cells, shared by every worker
//! ([`crate::Global`]): a `Send + Sync` value is one value for the process, any other stays with
//! the main thread, which traps when another thread uses it. A task that inherits the main
//! actor's isolation (`Task { }` in top-level code or in a `@MainActor` function) is started with
//! [`Task::spawn_local`], so it runs on the main thread, as Swift runs it on the main actor.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::future::Future;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

mod actor;
pub use actor::{Actor, ActorGuard, ActorQueue, enter, global_actor, isolated};

type LocalFuture = Pin<Box<dyn Future<Output = ()>>>;
type SendFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The id of the future passed to [`block_on`].
const MAIN: usize = usize::MAX;

/// The stack size of a worker thread (the main thread's is the system's).
const WORKER_STACK: usize = 64 << 20;

/// Locks `m`, ignoring poisoning: a poisoning panic is a trap, which ends the process.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where a task's future is kept, and so where its id is queued when it is woken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    /// the shared table and queue: a `Send` task
    Shared,
    /// the local table and queue of this worker: a task that is not `Send`
    Local(usize),
}

/// A ready queue entry: its ticket, the task's id, and where its future is kept (a `Send` task
/// that runs global-actor code is queued on the main thread's queue, [`hop_main`]).
type Entry = (u64, usize, Home);

struct Timer {
    at: Instant,
    seq: u64,
    waker: Waker,
    /// the sleep is still waiting for this timer
    live: Arc<AtomicBool>,
}

impl PartialEq for Timer {
    fn eq(&self, o: &Self) -> bool {
        (self.at, self.seq) == (o.at, o.seq)
    }
}
impl Eq for Timer {}
impl PartialOrd for Timer {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Timer {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.at, self.seq).cmp(&(o.at, o.seq))
    }
}

/// The queues, behind one lock.
struct Sched {
    /// ready `Send` tasks
    shared: VecDeque<Entry>,
    /// each worker's ready local tasks (and, on worker 0, the `Send` tasks that must run on the
    /// main thread)
    local: Vec<VecDeque<Entry>>,
    next_ticket: u64,
    timers: BinaryHeap<Reverse<Timer>>,
    /// workers waiting for work
    idle: usize,
    /// `main` returned: the workers stop
    done: bool,
}

impl Sched {
    /// Queues task `id`, whose future is kept in `home`, on `queue`'s queue.
    fn push(&mut self, id: usize, home: Home, queue: Home) {
        let t = self.next_ticket;
        self.next_ticket += 1;
        match queue {
            Home::Shared => self.shared.push_back((t, id, home)),
            Home::Local(w) => self.local[w].push_back((t, id, home)),
        }
    }

    /// The oldest of the fronts of worker `w`'s local queue and of the shared queue.
    fn pop(&mut self, w: usize) -> Option<(usize, Home)> {
        let l = self.local[w].front().map(|e| e.0);
        let s = self.shared.front().map(|e| e.0);
        let e = match (l, s) {
            (Some(a), Some(b)) if a < b => self.local[w].pop_front(),
            (Some(_), None) => self.local[w].pop_front(),
            (_, Some(_)) => self.shared.pop_front(),
            (None, None) => None,
        };
        e.map(|(_, id, home)| (id, home))
    }

    fn nothing_queued(&self) -> bool {
        self.shared.is_empty() && self.local.iter().all(|q| q.is_empty())
    }

    /// Drops the timers of finished or cancelled sleeps from the top of the heap.
    fn prune_timers(&mut self) {
        while self.timers.peek().is_some_and(|Reverse(t)| !t.live.load(Ordering::SeqCst)) {
            self.timers.pop();
        }
    }
}

/// A `Send` task's future, in the shared table.
struct SendSlot {
    future: Option<SendFuture>,
    waker: Arc<TaskWaker>,
    state: Arc<TaskState>,
    /// a worker is polling it (its future is out of the table)
    running: bool,
    /// it was woken and dequeued while running: queue it again after the poll
    notified: bool,
}

/// A local task's future, in its worker's table.
struct LocalSlot {
    future: Option<LocalFuture>,
    waker: Arc<TaskWaker>,
    state: Arc<TaskState>,
}

/// The executor, shared by its workers.
struct Executor {
    sched: Mutex<Sched>,
    cv: Condvar,
    tasks: Mutex<HashMap<usize, SendSlot>>,
    next_id: AtomicUsize,
    timer_seq: AtomicU64,
    workers: usize,
}

impl Executor {
    fn enqueue(&self, id: usize, home: Home, queue: Home) {
        lock(&self.sched).push(id, home, queue);
        self.cv.notify_all();
    }
}

struct TaskWaker {
    id: usize,
    home: Home,
    ex: Arc<Executor>,
    /// already in a ready queue (cleared when the task is polled)
    queued: AtomicBool,
    /// the task's [`TaskState::main_pins`]
    main_pins: Arc<AtomicUsize>,
}

impl TaskWaker {
    /// The queue the task goes to: its home's, or the main thread's while it runs global-actor
    /// code ([`hop_main`]).
    fn queue(&self) -> Home {
        if self.home == Home::Shared && self.main_pins.load(Ordering::SeqCst) > 0 { Home::Local(0) } else { self.home }
    }
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        if !self.queued.swap(true, Ordering::SeqCst) {
            self.ex.enqueue(self.id, self.home, self.queue());
        }
    }
}

/// One worker's own state: its local tasks, and the task it is polling.
struct Worker {
    index: usize,
    ex: Arc<Executor>,
    local: RefCell<HashMap<usize, LocalSlot>>,
    current: RefCell<Option<Arc<TaskState>>>,
    /// the polled task can move to another thread (a `Send` task)
    current_moves: std::cell::Cell<bool>,
}

thread_local! {
    static WORKER: RefCell<Option<Rc<Worker>>> = const { RefCell::new(None) };
}

fn worker() -> Rc<Worker> {
    WORKER
        .with(|w| w.borrow().clone())
        .unwrap_or_else(|| panic!("Fatal error: concurrency is used outside an async context"))
}

/// The state of a task visible to the code it runs: its cancellation flag, the waker that
/// resumes it, and the child tasks a cancellation reaches.
#[derive(Default)]
pub struct TaskState {
    cancelled: AtomicBool,
    waker: Mutex<Option<Waker>>,
    children: Mutex<Vec<Arc<TaskState>>>,
    /// how many [`MainGuard`]s the task holds: while there is one, it runs on the main thread
    main_pins: Arc<AtomicUsize>,
}

impl TaskState {
    /// Marks this task and its children cancelled, and wakes them so a sleeping one can throw.
    pub fn cancel(&self) {
        if self.cancelled.swap(true, Ordering::SeqCst) {
            return;
        }
        let w = lock(&self.waker).clone();
        if let Some(w) = w {
            w.wake();
        }
        let children: Vec<Arc<TaskState>> = lock(&self.children).clone();
        for c in children {
            c.cancel();
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
    /// Registers a child: cancelling this task cancels it. A child created after the
    /// cancellation starts cancelled.
    pub fn add_child(&self, child: Arc<TaskState>) {
        push_child(&mut lock(&self.children), child.clone());
        // (after the push: a concurrent `cancel` either sees the child or is seen here)
        if self.is_cancelled() {
            child.cancel();
        }
    }
}

/// Adds `child` to a list of child tasks, first dropping the finished ones (held by nothing else)
/// when the list is full, which keeps adding amortized O(1) (#319).
fn push_child(children: &mut Vec<Arc<TaskState>>, child: Arc<TaskState>) {
    if children.len() == children.capacity() {
        children.retain(|c| Arc::strong_count(c) > 1);
    }
    children.push(child);
}

/// The state of the task that is running now.
pub fn current_task() -> Arc<TaskState> {
    worker().current.borrow().clone().unwrap_or_default()
}

/// A key of the task that is running now (its state's address), for an actor's turn; `0`
/// outside a task.
fn current_task_key() -> usize {
    WORKER.with(|w| w.borrow().as_ref().and_then(|w| w.current.borrow().as_ref().map(|s| Arc::as_ptr(s) as usize))).unwrap_or(0)
}

/// Ends the process when the thread that owns it unwinds: a trap in a task on a worker stops
/// the program, as one on the main thread does (the panic message is already printed).
struct ExitOnTrap;

impl Drop for ExitOnTrap {
    fn drop(&mut self) {
        if std::thread::panicking() {
            std::process::exit(101);
        }
    }
}

/// [`block_on_threads`] with one worker per available CPU.
pub fn block_on<T>(main: impl Future<Output = T>) -> T {
    block_on_threads(0, main)
}

/// Runs `main` to completion on this thread (worker 0) with `threads` workers in all (`0`: one
/// per available CPU), together with every task it starts. This is the `main` of a program with
/// top-level `await`, or with an `async` `@main`, built with `--threads N`.
///
/// Tasks still unfinished when `main` returns are abandoned without being dropped, as a Swift
/// process exits without running them further (or their captures' `deinit`s).
pub fn block_on_threads<T>(threads: usize, main: impl Future<Output = T>) -> T {
    if WORKER.with(|w| w.borrow().is_some()) {
        panic!("Fatal error: a nested executor cannot run inside an async context");
    }
    let n = if threads == 0 { std::thread::available_parallelism().map_or(1, |n| n.get()) } else { threads };
    let ex = Arc::new(Executor {
        sched: Mutex::new(Sched {
            shared: VecDeque::new(),
            local: (0..n).map(|_| VecDeque::new()).collect(),
            next_ticket: 0,
            timers: BinaryHeap::new(),
            idle: 0,
            done: false,
        }),
        cv: Condvar::new(),
        tasks: Mutex::new(HashMap::new()),
        next_id: AtomicUsize::new(0),
        timer_seq: AtomicU64::new(0),
        workers: n,
    });
    for i in 1..n {
        let ex = ex.clone();
        let spawned = std::thread::Builder::new().name(format!("rustyswift-worker-{i}")).stack_size(WORKER_STACK).spawn(move || {
            let _exit = ExitOnTrap;
            let w = enter_worker(i, ex);
            run(&w, None);
            leave(w);
        });
        if let Err(e) = spawned {
            panic!("Fatal error: cannot start a worker thread: {e}");
        }
    }
    let w = enter_worker(0, ex.clone());
    let main_state = Arc::new(TaskState::default());
    let main_waker =
        Arc::new(TaskWaker { id: MAIN, home: Home::Local(0), ex: ex.clone(), queued: AtomicBool::new(true), main_pins: main_state.main_pins.clone() });
    let waker = Waker::from(main_waker.clone());
    *lock(&main_state.waker) = Some(waker.clone());
    ex.enqueue(MAIN, Home::Local(0), Home::Local(0));
    let mut main = pin!(main);
    let mut result = None;
    run(
        &w,
        Some(&mut |w: &Worker| {
            main_waker.queued.store(false, Ordering::SeqCst);
            *w.current.borrow_mut() = Some(main_state.clone());
            w.current_moves.set(false);
            let r = main.as_mut().poll(&mut Context::from_waker(&waker));
            *w.current.borrow_mut() = None;
            match r {
                Poll::Ready(v) => {
                    result = Some(v);
                    true
                }
                Poll::Pending => false,
            }
        }),
    );
    lock(&ex.sched).done = true;
    ex.cv.notify_all();
    leave(w);
    result.expect("the main task finished")
}

fn enter_worker(index: usize, ex: Arc<Executor>) -> Rc<Worker> {
    let w = Rc::new(Worker { index, ex, local: RefCell::new(HashMap::new()), current: RefCell::new(None), current_moves: std::cell::Cell::new(false) });
    WORKER.with(|c| *c.borrow_mut() = Some(w.clone()));
    w
}

fn leave(w: Rc<Worker>) {
    WORKER.with(|c| c.borrow_mut().take());
    // a Swift program ends without finishing (or destroying) its other tasks
    let leftover: Vec<LocalSlot> = w.local.borrow_mut().drain().map(|(_, s)| s).collect();
    std::mem::forget(leftover);
    std::mem::forget(w);
}

/// What a worker found to do.
enum Job {
    Run(usize, Home),
    Fire(Waker),
    Stop,
}

/// Runs ready tasks until the executor is done. Worker 0 also polls `main` (`poll_main`, which
/// returns `true` once `main` has returned).
fn run(w: &Worker, mut poll_main: Option<&mut dyn FnMut(&Worker) -> bool>) {
    loop {
        match next_job(w) {
            Job::Stop => return,
            Job::Fire(waker) => waker.wake(),
            Job::Run(MAIN, _) => {
                if let Some(p) = poll_main.as_mut()
                    && p(w)
                {
                    return;
                }
            }
            Job::Run(id, Home::Shared) => poll_shared(w, id),
            Job::Run(id, Home::Local(_)) => poll_local(w, id),
        }
    }
}

fn next_job(w: &Worker) -> Job {
    let ex = &w.ex;
    let mut s = lock(&ex.sched);
    loop {
        if let Some((id, home)) = s.pop(w.index) {
            return Job::Run(id, home);
        }
        if s.done {
            return Job::Stop;
        }
        s.prune_timers();
        let deadline = s.timers.peek().map(|Reverse(t)| t.at);
        if let Some(at) = deadline {
            let now = Instant::now();
            if at <= now {
                let Some(Reverse(t)) = s.timers.pop() else { continue };
                return Job::Fire(t.waker);
            }
            s.idle += 1;
            s = ex.cv.wait_timeout(s, at - now).unwrap_or_else(|e| e.into_inner()).0;
            s.idle -= 1;
            continue;
        }
        if s.idle + 1 == ex.workers && s.nothing_queued() {
            // every other worker waits, nothing is queued and no timer is pending
            drop(s);
            panic!("Fatal error: all tasks are suspended; nothing can resume them");
        }
        s.idle += 1;
        s = ex.cv.wait(s).unwrap_or_else(|e| e.into_inner());
        s.idle -= 1;
    }
}

fn poll_shared(w: &Worker, id: usize) {
    let ex = &w.ex;
    // take the future out, so the task can spawn while it is polled, and so no other worker
    // polls it at the same time
    let (mut future, waker, state) = {
        let mut tasks = lock(&ex.tasks);
        let Some(slot) = tasks.get_mut(&id) else { return };
        if slot.running {
            slot.notified = true;
            return;
        }
        let Some(f) = slot.future.take() else { return };
        slot.running = true;
        (f, slot.waker.clone(), slot.state.clone())
    };
    waker.queued.store(false, Ordering::SeqCst);
    let queue = waker.clone();
    let wk = Waker::from(waker);
    *w.current.borrow_mut() = Some(state);
    w.current_moves.set(true);
    let r = future.as_mut().poll(&mut Context::from_waker(&wk));
    *w.current.borrow_mut() = None;
    let mut tasks = lock(&ex.tasks);
    match r {
        Poll::Ready(()) => {
            let done = tasks.remove(&id);
            drop(tasks);
            drop(done);
            drop(future);
        }
        Poll::Pending => {
            let again = tasks.get_mut(&id).is_some_and(|slot| {
                slot.future = Some(future);
                slot.running = false;
                std::mem::take(&mut slot.notified)
            });
            drop(tasks);
            if again {
                ex.enqueue(id, Home::Shared, queue.queue());
            }
        }
    }
}

fn poll_local(w: &Worker, id: usize) {
    let (mut future, waker, state) = {
        let mut tasks = w.local.borrow_mut();
        let Some(slot) = tasks.get_mut(&id) else { return };
        let Some(f) = slot.future.take() else { return };
        (f, slot.waker.clone(), slot.state.clone())
    };
    waker.queued.store(false, Ordering::SeqCst);
    let wk = Waker::from(waker);
    *w.current.borrow_mut() = Some(state);
    w.current_moves.set(false);
    let r = future.as_mut().poll(&mut Context::from_waker(&wk));
    *w.current.borrow_mut() = None;
    match r {
        Poll::Ready(()) => {
            let done = w.local.borrow_mut().remove(&id);
            drop(done);
        }
        Poll::Pending => {
            if let Some(slot) = w.local.borrow_mut().get_mut(&id) {
                slot.future = Some(future);
            }
        }
    }
}

/// Where a spawned future goes (§4): to the shared queue when it is `Send`, else to the local
/// queue of the worker that spawns it. Chosen by specialization, at monomorphization, where the
/// future's type is known (also in generic code).
trait Place: Future<Output = ()> + Sized + 'static {
    fn place(self, state: Arc<TaskState>, parent: Option<&Arc<TaskState>>);
}

impl<F: Future<Output = ()> + 'static> Place for F {
    default fn place(self, state: Arc<TaskState>, parent: Option<&Arc<TaskState>>) {
        spawn_local_with(Box::pin(self), state, parent);
    }
}

impl<F: Future<Output = ()> + Send + 'static> Place for F {
    fn place(self, state: Arc<TaskState>, parent: Option<&Arc<TaskState>>) {
        spawn_shared_with(Box::pin(self), state, parent);
    }
}

/// The waker of a new task, registered in its state; the task becomes a child of `parent`.
fn new_waker(ex: &Arc<Executor>, id: usize, home: Home, state: &Arc<TaskState>, parent: Option<&Arc<TaskState>>) -> Arc<TaskWaker> {
    let waker = Arc::new(TaskWaker { id, home, ex: ex.clone(), queued: AtomicBool::new(true), main_pins: state.main_pins.clone() });
    *lock(&state.waker) = Some(Waker::from(waker.clone()));
    if let Some(p) = parent {
        p.add_child(state.clone());
    }
    waker
}

fn spawn_shared_with(f: SendFuture, state: Arc<TaskState>, parent: Option<&Arc<TaskState>>) {
    let w = worker();
    let ex = &w.ex;
    let id = ex.next_id.fetch_add(1, Ordering::SeqCst);
    let waker = new_waker(ex, id, Home::Shared, &state, parent);
    let queue = waker.queue();
    lock(&ex.tasks).insert(id, SendSlot { future: Some(f), waker, state, running: false, notified: false });
    ex.enqueue(id, Home::Shared, queue);
}

fn spawn_local_with(f: LocalFuture, state: Arc<TaskState>, parent: Option<&Arc<TaskState>>) {
    let w = worker();
    let ex = &w.ex;
    let id = ex.next_id.fetch_add(1, Ordering::SeqCst);
    let home = Home::Local(w.index);
    let waker = new_waker(ex, id, home, &state, parent);
    w.local.borrow_mut().insert(id, LocalSlot { future: Some(f), waker, state });
    ex.enqueue(id, home, home);
}

/// Starts `f` as a new task of the running executor, a child of `parent` when given; returns
/// its state. It first runs after the tasks that are ready now.
pub fn spawn(f: impl Future<Output = ()> + 'static, parent: Option<&Arc<TaskState>>) -> Arc<TaskState> {
    let state = Arc::new(TaskState::default());
    f.place(state.clone(), parent);
    state
}

/// A Swift `Task`: the handle of an unstructured task (`Task { … }`, `Task.detached { … }`) or of
/// an `async let` child. Copies share the task. `T` is the body's result, a `Result` for a
/// throwing body.
pub struct Task<T> {
    inner: Arc<TaskInner<T>>,
}

struct Done<T> {
    result: Option<T>,
    finished: bool,
    /// tasks waiting for the result
    waiters: Vec<Waker>,
}

struct TaskInner<T> {
    done: Mutex<Done<T>>,
    state: Arc<TaskState>,
}

impl<T> Clone for Task<T> {
    fn clone(&self) -> Self {
        Task { inner: self.inner.clone() }
    }
}

impl<T: 'static> Task<T> {
    /// `Task { body }`: starts `body` as a new top-level task (not a child of the current task:
    /// cancelling the current task does not cancel it, as in Swift). It runs on any worker when
    /// its future is `Send`, else on this one.
    pub fn spawn(body: impl Future<Output = T> + 'static) -> Task<T> {
        Self::start(body, None, false)
    }

    /// `Task { body }` that inherits an actor's isolation (in top-level code, a `@MainActor`
    /// function or an actor): it runs on this worker, as Swift runs it on the actor.
    pub fn spawn_local(body: impl Future<Output = T> + 'static) -> Task<T> {
        Self::start(body, None, true)
    }

    /// `Task.detached { body }`: like [`Task::spawn`]; the compiler wraps the body in
    /// [`super::local::detach`] when the program has task-local values, so it starts without them.
    pub fn detached(body: impl Future<Output = T> + 'static) -> Task<T> {
        Self::start(body, None, false)
    }

    /// `async let x = e`: starts `e` as a child of the current task; cancelling the current task
    /// cancels it.
    pub fn spawn_child(body: impl Future<Output = T> + 'static) -> Task<T> {
        let parent = current_task();
        Self::start(body, Some(&parent), false)
    }

    fn start(body: impl Future<Output = T> + 'static, parent: Option<&Arc<TaskState>>, local: bool) -> Task<T> {
        let state = Arc::new(TaskState::default());
        let inner = Arc::new(TaskInner { done: Mutex::new(Done { result: None, finished: false, waiters: vec![] }), state: state.clone() });
        let done = inner.clone();
        let wrapped = async move {
            let v = body.await;
            let waiters = {
                let mut d = lock(&done.done);
                d.result = Some(v);
                d.finished = true;
                std::mem::take(&mut d.waiters)
            };
            for w in waiters {
                w.wake();
            }
        };
        if local {
            spawn_local_with(Box::pin(wrapped), state, parent);
        } else {
            wrapped.place(state, parent);
        }
        Task { inner }
    }

    fn is_finished(&self) -> bool {
        lock(&self.inner.done).finished
    }

    /// Waits for the result and hands it to `read`.
    fn wait<R>(&self, mut read: impl FnMut(&mut Option<T>) -> R) -> impl Future<Output = R> {
        let inner = self.inner.clone();
        std::future::poll_fn(move |cx| {
            let mut d = lock(&inner.done);
            if d.finished {
                return Poll::Ready(read(&mut d.result));
            }
            d.waiters.push(cx.waker().clone());
            Poll::Pending
        })
    }

    /// `await t.value` for a non-throwing task. Every read gets the result (a copy).
    pub fn value(&self) -> impl Future<Output = T>
    where
        T: Clone,
    {
        self.wait(|slot| slot.clone().expect("task result"))
    }

    /// `t.cancel()`: marks the task (and its children) cancelled. It keeps running until it
    /// checks: cancellation is cooperative.
    pub fn cancel(&self) {
        self.inner.state.cancel();
    }

    /// `t.isCancelled`
    pub fn isCancelled(&self) -> bool {
        self.inner.state.is_cancelled()
    }
}

impl<V: Clone + 'static, E: 'static> Task<Result<V, E>> {
    /// `try await t.value` for a throwing task: the value (a copy), or the error it threw. The
    /// error is handed out once (an error is not copyable); reading it again traps.
    pub fn try_value(&self) -> impl Future<Output = Result<V, E>> {
        self.wait(|slot| match slot {
            Some(Ok(v)) => Ok(v.clone()),
            Some(Err(_)) => slot.take().expect("task result"),
            None => panic!("Fatal error: the error of a failed task was already read"),
        })
    }
}

/// An `async let` child task. When the scope that declared it ends, a child that was not
/// awaited is cancelled (Swift also waits for it; here it finishes on its own, or is abandoned
/// when the program ends).
pub struct AsyncLet<T: 'static>(Task<T>);

impl<T: 'static> AsyncLet<T> {
    pub fn spawn(body: impl Future<Output = T> + 'static) -> AsyncLet<T> {
        AsyncLet(Task::spawn_child(body))
    }
    /// `await x`
    pub fn value(&self) -> impl Future<Output = T>
    where
        T: Clone,
    {
        self.0.value()
    }
}

impl<V: Clone + 'static, E: 'static> AsyncLet<Result<V, E>> {
    /// `try await x`
    pub fn try_value(&self) -> impl Future<Output = Result<V, E>> {
        self.0.try_value()
    }
}

impl<T: 'static> Drop for AsyncLet<T> {
    fn drop(&mut self) {
        if !self.0.is_finished() {
            self.0.cancel();
        }
    }
}

/// The part of a task group that its children update.
struct GroupState<T> {
    /// children still running
    running: usize,
    /// finished children's results, in completion order
    done: VecDeque<T>,
    /// the task waiting in `next()`
    waiter: Option<Waker>,
}

/// The state shared by a task group's handles and its children.
struct GroupInner<T> {
    state: Mutex<GroupState<T>>,
    children: Mutex<Vec<Arc<TaskState>>>,
    cancelled: AtomicBool,
}

impl<T: 'static> GroupInner<T> {
    fn new() -> Arc<Self> {
        Arc::new(GroupInner {
            state: Mutex::new(GroupState { running: 0, done: VecDeque::new(), waiter: None }),
            children: Mutex::new(vec![]),
            cancelled: AtomicBool::new(false),
        })
    }

    /// Starts a child of the current task (the one running the group's body).
    fn add(self: &Arc<Self>, body: impl Future<Output = T> + 'static) {
        let state = Arc::new(TaskState::default());
        push_child(&mut lock(&self.children), state.clone());
        if self.cancelled.load(Ordering::SeqCst) {
            state.cancelled.store(true, Ordering::SeqCst);
        }
        lock(&self.state).running += 1;
        let group = self.clone();
        let parent = current_task();
        let child = async move {
            let v = body.await;
            let w = {
                let mut s = lock(&group.state);
                s.running -= 1;
                s.done.push_back(v);
                s.waiter.take()
            };
            if let Some(w) = w {
                w.wake();
            }
        };
        child.place(state, Some(&parent));
    }

    /// The next result in completion order; `None` when no child is left.
    fn next(self: &Arc<Self>) -> impl Future<Output = Option<T>> + use<T> {
        let group = self.clone();
        std::future::poll_fn(move |cx| {
            let mut s = lock(&group.state);
            if let Some(v) = s.done.pop_front() {
                return Poll::Ready(Some(v));
            }
            if s.running == 0 {
                return Poll::Ready(None);
            }
            s.waiter = Some(cx.waker().clone());
            Poll::Pending
        })
    }

    fn cancel_all(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        let children: Vec<Arc<TaskState>> = lock(&self.children).clone();
        for c in children {
            c.cancel();
        }
    }

    fn is_empty(&self) -> bool {
        let s = lock(&self.state);
        s.running == 0 && s.done.is_empty()
    }
}

/// `withTaskGroup(of: T.self) { group in … }`: the group's handle (copies share the group).
pub struct TaskGroup<T: 'static> {
    inner: Arc<GroupInner<T>>,
}

impl<T: 'static> Clone for TaskGroup<T> {
    fn clone(&self) -> Self {
        TaskGroup { inner: self.inner.clone() }
    }
}

impl<T: 'static> TaskGroup<T> {
    /// `group.addTask { … }`
    pub fn addTask(&self, body: impl Future<Output = T> + 'static) {
        self.inner.add(body);
    }
    /// `await group.next()`, `for await v in group`: results in completion order.
    pub fn next(&self) -> impl Future<Output = Option<T>> + use<T> {
        self.inner.next()
    }
    /// `await group.waitForAll()`
    pub async fn waitForAll(&self) {
        while self.inner.next().await.is_some() {}
    }
    /// The remaining results in completion order, for the group's sequence algorithms
    /// (`await group.reduce(into: []) { … }`)
    pub async fn ts_collect(&self) -> Vec<T> {
        let mut out = Vec::new();
        while let Some(v) = self.inner.next().await {
            out.push(v);
        }
        out
    }
    /// `group.cancelAll()`: cancels the running children and every child added later.
    pub fn cancelAll(&self) {
        self.inner.cancel_all();
    }
    /// `group.isEmpty`: no child is running and every result has been read.
    pub fn isEmpty(&self) -> bool {
        self.inner.is_empty()
    }
    /// `group.isCancelled`
    pub fn isCancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst) || is_cancelled()
    }
}

/// `await withTaskGroup(of: T.self) { group in body }`. When the body returns, the children
/// still running are awaited (their results are dropped), as in Swift.
pub async fn with_task_group<T: 'static, R>(body: impl AsyncFnOnce(TaskGroup<T>) -> R) -> R {
    let group = TaskGroup { inner: GroupInner::new() };
    let r = body(group.clone()).await;
    group.waitForAll().await;
    r
}

/// `withThrowingTaskGroup(of: T.self) { group in … }`: the group's handle. A child's error
/// comes out of `next()`.
pub struct ThrowingTaskGroup<T: 'static, E: 'static> {
    inner: Arc<GroupInner<Result<T, E>>>,
}

impl<T: 'static, E: 'static> Clone for ThrowingTaskGroup<T, E> {
    fn clone(&self) -> Self {
        ThrowingTaskGroup { inner: self.inner.clone() }
    }
}

impl<T: 'static, E: 'static> ThrowingTaskGroup<T, E> {
    /// `group.addTask { … }` (a throwing body)
    pub fn addTask(&self, body: impl Future<Output = Result<T, E>> + 'static) {
        self.inner.add(body);
    }
    /// `try await group.next()`, `for try await v in group`: the next result in completion
    /// order, or the error a child threw.
    pub fn next(&self) -> impl Future<Output = Result<Option<T>, E>> + use<T, E> {
        let f = self.inner.next();
        async move { f.await.transpose() }
    }
    /// `try await group.waitForAll()`: the first error a child threw.
    pub async fn waitForAll(&self) -> Result<(), E> {
        while let Some(r) = self.inner.next().await {
            r?;
        }
        Ok(())
    }
    /// The remaining results in completion order, or the first error a child threw
    /// (`try await group.reduce(into: []) { … }`)
    pub async fn ts_collect(&self) -> Result<Vec<T>, E> {
        let mut out = Vec::new();
        while let Some(r) = self.inner.next().await {
            out.push(r?);
        }
        Ok(out)
    }
    /// `group.cancelAll()`
    pub fn cancelAll(&self) {
        self.inner.cancel_all();
    }
    /// `group.isEmpty`
    pub fn isEmpty(&self) -> bool {
        self.inner.is_empty()
    }
    /// `group.isCancelled`
    pub fn isCancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst) || is_cancelled()
    }
}

/// `try await withThrowingTaskGroup(of: T.self) { group in body }`. When the body throws, the
/// children are cancelled, awaited, and the error is rethrown; when it returns, the children
/// still running are awaited and their errors dropped, as in Swift.
pub async fn with_throwing_task_group<T: 'static, E: 'static, R>(
    body: impl AsyncFnOnce(ThrowingTaskGroup<T, E>) -> Result<R, E>,
) -> Result<R, E> {
    let group = ThrowingTaskGroup { inner: GroupInner::new() };
    let r = body(group.clone()).await;
    if r.is_err() {
        group.cancelAll();
    }
    while group.inner.next().await.is_some() {}
    r
}

/// `Task.isCancelled`
pub fn is_cancelled() -> bool {
    current_task().is_cancelled()
}

/// `try Task.checkCancellation()`
pub fn check_cancellation() -> Result<(), super::CancellationError> {
    if is_cancelled() { Err(super::CancellationError) } else { Ok(()) }
}

/// `await Task.yield()`: lets every task that is ready now run first.
pub fn yield_now() -> impl Future<Output = ()> {
    let mut yielded = false;
    std::future::poll_fn(move |cx| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    })
}

/// Held while a task runs code isolated to a global actor (`@MainActor` or another): the task
/// stays on the main thread until it is dropped.
pub struct MainGuard(Arc<AtomicUsize>);

impl Drop for MainGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `{ let _g = hop_main().await; isolated_call() }`: moves the running task to the main thread,
/// where it stays while the guard lives. In stage 3 every global actor runs its code on the main
/// thread, one job at a time, as all code ran before; stage 4 gives each actor its own queue
/// (docs/design/proposals/multithreaded-concurrency.md §5.3). A task that is not `Send` cannot
/// move: on another worker it runs the code where it is.
pub fn hop_main() -> impl Future<Output = MainGuard> {
    let mut asked = false;
    std::future::poll_fn(move |cx| {
        let w = worker();
        let st = current_task();
        if !asked {
            asked = true;
            st.main_pins.fetch_add(1, Ordering::SeqCst);
        }
        if w.index == 0 || !w.current_moves.get() {
            return Poll::Ready(MainGuard(st.main_pins.clone()));
        }
        // woken now, it is queued on the main thread's queue
        cx.waker().wake_by_ref();
        Poll::Pending
    })
}

/// `try await Task.sleep(nanoseconds: n)`: resumes after `n` nanoseconds; throws
/// `CancellationError` (at once, or when cancelled while asleep) in a cancelled task.
pub fn sleep_ns(nanoseconds: u64) -> Sleep {
    Sleep { nanoseconds, deadline: None, live: Arc::new(AtomicBool::new(true)) }
}

/// The future of [`sleep_ns`]. Its timer is dropped from the executor's consideration once the
/// sleep ends (or is cancelled), so a cancelled long sleep never delays the program.
pub struct Sleep {
    nanoseconds: u64,
    deadline: Option<Instant>,
    live: Arc<AtomicBool>,
}

impl Future for Sleep {
    type Output = Result<(), super::CancellationError>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if current_task().is_cancelled() {
            self.live.store(false, Ordering::SeqCst);
            return Poll::Ready(Err(super::CancellationError));
        }
        match self.deadline {
            Some(at) if Instant::now() >= at => {
                self.live.store(false, Ordering::SeqCst);
                Poll::Ready(Ok(()))
            }
            Some(_) => Poll::Pending,
            None => {
                let at = Instant::now() + Duration::from_nanos(self.nanoseconds);
                self.deadline = Some(at);
                let w = worker();
                let seq = w.ex.timer_seq.fetch_add(1, Ordering::SeqCst);
                lock(&w.ex.sched).timers.push(Reverse(Timer { at, seq, waker: cx.waker().clone(), live: self.live.clone() }));
                // a waiting worker may now have an earlier deadline to wait for
                w.ex.cv.notify_all();
                Poll::Pending
            }
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        self.live.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests;

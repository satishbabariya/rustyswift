//! Swift concurrency: a single-threaded, deterministic executor (`std` only, no `unsafe`).
//!
//! The compiler lowers `async func` to `async fn` and `await e` to `e.await`. Code that awaits at
//! the top level, or an `@main` type with `static func main() async`, runs inside
//! [`block_on`]. Generated code only calls the functions of this module, never an executor
//! type, so another backend could provide the same entry points (`docs/DESIGN.md`,
//! "Concurrency").
//!
//! **Scheduling.**
//! - Ready tasks run in FIFO order on the calling thread.
//! - A task gives up the thread only at an `.await` that returns `Pending`.
//! - A timer (`Task.sleep`) fires only when no task is ready. Timers fire one at a time, in
//!   `(deadline, registration order)` order. Before firing, the executor waits in real time
//!   until the deadline if it is still in the future.
//!
//! So the interleaving of tasks never depends on how fast the machine is, and every run of a
//! program prints the same output.
//!
//! **Deadlock.** If the main task is waiting while no task is ready and no timer is pending,
//! nothing can ever resume it. Swift hangs in that case; rustyswift traps.
//!
//! **Wakers.** Each task has one `Arc<TaskWaker>` (`std::task::Wake`). Waking pushes the
//! task's id onto the shared ready queue, once until the task is polled again. The futures
//! themselves stay on this thread, in a thread-local table, so they need not be `Send`.

#![forbid(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::future::Future;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

pub mod local;
pub mod stream;
pub use local::{task_local_get, with_task_local, with_task_local_async};
pub use stream::{
    AsyncIteratorProtocol, AsyncSequence, AsyncStream, AsyncStreamIterator, AsyncThrowingStream, AsyncThrowingStreamIterator, BufferingPolicy, CheckedContinuation, Continuation, Termination, ThrowingTermination, YieldResult, with_checked_continuation,
    with_checked_throwing_continuation,
};

type BoxFuture = Pin<Box<dyn Future<Output = ()>>>;

/// The id of the future passed to [`block_on`].
const MAIN: usize = usize::MAX;

/// The ids of the tasks that are ready to run, in wake order.
#[derive(Default)]
struct ReadyQueue {
    ids: Mutex<VecDeque<usize>>,
}

impl ReadyQueue {
    fn push(&self, id: usize) {
        self.ids.lock().unwrap_or_else(|e| e.into_inner()).push_back(id);
    }
    fn pop(&self) -> Option<usize> {
        self.ids.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }
}

struct TaskWaker {
    id: usize,
    queue: Arc<ReadyQueue>,
    /// already in the ready queue (cleared when the task is polled)
    queued: AtomicBool,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        if !self.queued.swap(true, Ordering::SeqCst) {
            self.queue.push(self.id);
        }
    }
}

/// The state of a task visible to the code it runs: its cancellation flag, the waker that
/// resumes it, and the child tasks a cancellation reaches.
#[derive(Default)]
pub struct TaskState {
    cancelled: Cell<bool>,
    waker: RefCell<Option<Waker>>,
    children: RefCell<Vec<Rc<TaskState>>>,
}

impl TaskState {
    /// Marks this task and its children cancelled, and wakes them so a sleeping one can throw.
    pub fn cancel(&self) {
        if self.cancelled.replace(true) {
            return;
        }
        if let Some(w) = self.waker.borrow().as_ref() {
            w.wake_by_ref();
        }
        let children: Vec<Rc<TaskState>> = self.children.borrow().clone();
        for c in children {
            c.cancel();
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }
    /// Registers a child: cancelling this task cancels it. A child created after the
    /// cancellation starts cancelled.
    pub fn add_child(&self, child: Rc<TaskState>) {
        if self.cancelled.get() {
            child.cancelled.set(true);
        }
        push_child(&mut self.children.borrow_mut(), child);
    }
}

/// Adds `child` to a list of child tasks, first dropping the finished ones (held by nothing else)
/// when the list is full. Pruning only when the list would grow keeps adding amortized O(1):
/// pruning on every add made a group of n children O(n²) (#319).
fn push_child(children: &mut Vec<Rc<TaskState>>, child: Rc<TaskState>) {
    if children.len() == children.capacity() {
        children.retain(|c| Rc::strong_count(c) > 1);
    }
    children.push(child);
}

struct Slot {
    future: Option<BoxFuture>,
    waker: Arc<TaskWaker>,
    state: Rc<TaskState>,
}

struct Timer {
    at: Instant,
    seq: u64,
    waker: Waker,
    /// the sleep is still waiting for this timer
    live: Rc<Cell<bool>>,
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

struct Executor {
    queue: Arc<ReadyQueue>,
    tasks: RefCell<HashMap<usize, Slot>>,
    next_id: Cell<usize>,
    timers: RefCell<BinaryHeap<Reverse<Timer>>>,
    timer_seq: Cell<u64>,
    /// the task being polled
    current: RefCell<Option<Rc<TaskState>>>,
}

thread_local! {
    static EXECUTOR: RefCell<Option<Rc<Executor>>> = const { RefCell::new(None) };
}

fn executor() -> Rc<Executor> {
    EXECUTOR
        .with(|e| e.borrow().clone())
        .unwrap_or_else(|| panic!("Fatal error: concurrency is used outside an async context"))
}

/// The state of the task that is running now.
pub fn current_task() -> Rc<TaskState> {
    executor().current.borrow().clone().unwrap_or_default()
}

/// Runs `main` to completion on this thread, together with every task it starts. This is the
/// `main` of a program with top-level `await`, or with an `async` `@main`.
///
/// Tasks still unfinished when `main` returns are abandoned without being dropped, as a Swift
/// process exits without running them further (or their captures' `deinit`s).
pub fn block_on<T>(main: impl Future<Output = T>) -> T {
    let ex = Rc::new(Executor {
        queue: Arc::new(ReadyQueue::default()),
        tasks: RefCell::new(HashMap::new()),
        next_id: Cell::new(0),
        timers: RefCell::new(BinaryHeap::new()),
        timer_seq: Cell::new(0),
        current: RefCell::new(None),
    });
    let outer = EXECUTOR.with(|e| e.replace(Some(ex.clone())));
    if outer.is_some() {
        panic!("Fatal error: a nested executor cannot run inside an async context");
    }
    let main_waker = Arc::new(TaskWaker { id: MAIN, queue: ex.queue.clone(), queued: AtomicBool::new(true) });
    let main_state = Rc::new(TaskState::default());
    let waker = Waker::from(main_waker.clone());
    *main_state.waker.borrow_mut() = Some(waker.clone());
    ex.queue.push(MAIN);
    let mut main = pin!(main);
    let result = loop {
        let Some(id) = ex.queue.pop() else {
            if !fire_next_timer(&ex) {
                panic!("Fatal error: all tasks are suspended; nothing can resume them");
            }
            continue;
        };
        if id == MAIN {
            main_waker.queued.store(false, Ordering::SeqCst);
            *ex.current.borrow_mut() = Some(main_state.clone());
            let mut cx = Context::from_waker(&waker);
            let r = main.as_mut().poll(&mut cx);
            *ex.current.borrow_mut() = None;
            if let Poll::Ready(v) = r {
                break v;
            }
            continue;
        }
        poll_task(&ex, id);
    };
    let leftover: Vec<Slot> = ex.tasks.borrow_mut().drain().map(|(_, s)| s).collect();
    EXECUTOR.with(|e| e.replace(None));
    // a Swift program ends without finishing (or destroying) its other tasks
    std::mem::forget(leftover);
    result
}

fn poll_task(ex: &Rc<Executor>, id: usize) {
    // take the future out, so the task can spawn while it is polled
    let (future, waker, state) = {
        let mut tasks = ex.tasks.borrow_mut();
        let Some(slot) = tasks.get_mut(&id) else { return };
        let Some(f) = slot.future.take() else { return };
        (f, slot.waker.clone(), slot.state.clone())
    };
    waker.queued.store(false, Ordering::SeqCst);
    let mut future = future;
    let w = Waker::from(waker);
    *ex.current.borrow_mut() = Some(state);
    let r = future.as_mut().poll(&mut Context::from_waker(&w));
    *ex.current.borrow_mut() = None;
    match r {
        Poll::Ready(()) => {
            ex.tasks.borrow_mut().remove(&id);
        }
        Poll::Pending => {
            if let Some(slot) = ex.tasks.borrow_mut().get_mut(&id) {
                slot.future = Some(future);
            }
        }
    }
}

/// Fires the earliest timer, waiting until its deadline. `false` when there is none.
fn fire_next_timer(ex: &Rc<Executor>) -> bool {
    let t = loop {
        let Some(Reverse(t)) = ex.timers.borrow_mut().pop() else { return false };
        if t.live.get() {
            break t;
        }
    };
    let now = Instant::now();
    if t.at > now {
        std::thread::sleep(t.at - now);
    }
    t.waker.wake();
    true
}

/// Starts `f` as a new task of the running executor, a child of `parent` when given; returns
/// its state. It first runs after the tasks that are ready now.
pub fn spawn(f: impl Future<Output = ()> + 'static, parent: Option<&Rc<TaskState>>) -> Rc<TaskState> {
    let state = Rc::new(TaskState::default());
    spawn_with(f, state.clone(), parent);
    state
}

fn spawn_with(f: impl Future<Output = ()> + 'static, state: Rc<TaskState>, parent: Option<&Rc<TaskState>>) {
    let ex = executor();
    let id = ex.next_id.get();
    ex.next_id.set(id + 1);
    let waker = Arc::new(TaskWaker { id, queue: ex.queue.clone(), queued: AtomicBool::new(true) });
    *state.waker.borrow_mut() = Some(Waker::from(waker.clone()));
    if let Some(p) = parent {
        p.add_child(state.clone());
    }
    ex.tasks.borrow_mut().insert(id, Slot { future: Some(Box::pin(f)), waker, state });
    ex.queue.push(id);
}

/// A Swift `Task`: the handle of an unstructured task (`Task { … }`, `Task.detached { … }`) or of
/// an `async let` child. Copies share the task. `T` is the body's result, a `Result` for a
/// throwing body.
pub struct Task<T> {
    inner: Rc<TaskInner<T>>,
}

struct TaskInner<T> {
    result: RefCell<Option<T>>,
    finished: Cell<bool>,
    /// tasks waiting for the result
    waiters: RefCell<Vec<Waker>>,
    state: Rc<TaskState>,
}

impl<T> Clone for Task<T> {
    fn clone(&self) -> Self {
        Task { inner: self.inner.clone() }
    }
}

impl<T: 'static> Task<T> {
    /// `Task { body }`: starts `body` as a new top-level task (not a child of the current task:
    /// cancelling the current task does not cancel it, as in Swift).
    pub fn spawn(body: impl Future<Output = T> + 'static) -> Task<T> {
        Self::start(body, None)
    }

    /// `Task.detached { body }`: like [`Task::spawn`]; the compiler wraps the body in
    /// [`local::detach`] when the program has task-local values, so it starts without them.
    pub fn detached(body: impl Future<Output = T> + 'static) -> Task<T> {
        Self::start(body, None)
    }

    /// `async let x = e`: starts `e` as a child of the current task; cancelling the current task
    /// cancels it.
    pub fn spawn_child(body: impl Future<Output = T> + 'static) -> Task<T> {
        let parent = current_task();
        Self::start(body, Some(&parent))
    }

    fn start(body: impl Future<Output = T> + 'static, parent: Option<&Rc<TaskState>>) -> Task<T> {
        let state = Rc::new(TaskState::default());
        let inner = Rc::new(TaskInner { result: RefCell::new(None), finished: Cell::new(false), waiters: RefCell::new(vec![]), state: state.clone() });
        let done = inner.clone();
        let wrapped = async move {
            let v = body.await;
            *done.result.borrow_mut() = Some(v);
            done.finished.set(true);
            let waiters = std::mem::take(&mut *done.waiters.borrow_mut());
            for w in waiters {
                w.wake();
            }
        };
        spawn_with(wrapped, state, parent);
        Task { inner }
    }

    /// Waits for the result and hands it to `read`.
    fn wait<R>(&self, mut read: impl FnMut(&mut Option<T>) -> R) -> impl Future<Output = R> {
        let inner = self.inner.clone();
        std::future::poll_fn(move |cx| {
            if inner.finished.get() {
                return Poll::Ready(read(&mut inner.result.borrow_mut()));
            }
            inner.waiters.borrow_mut().push(cx.waker().clone());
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
        if !self.0.inner.finished.get() {
            self.0.cancel();
        }
    }
}

/// The state shared by a task group's handles and its children.
struct GroupInner<T> {
    /// children still running
    running: Cell<usize>,
    /// finished children's results, in completion order
    done: RefCell<VecDeque<T>>,
    /// the task waiting in `next()`
    waiter: RefCell<Option<Waker>>,
    children: RefCell<Vec<Rc<TaskState>>>,
    cancelled: Cell<bool>,
}

impl<T: 'static> GroupInner<T> {
    fn new() -> Rc<Self> {
        Rc::new(GroupInner {
            running: Cell::new(0),
            done: RefCell::new(VecDeque::new()),
            waiter: RefCell::new(None),
            children: RefCell::new(vec![]),
            cancelled: Cell::new(false),
        })
    }

    /// Starts a child of the current task (the one running the group's body).
    fn add(self: &Rc<Self>, body: impl Future<Output = T> + 'static) {
        let state = Rc::new(TaskState::default());
        if self.cancelled.get() {
            state.cancelled.set(true);
        }
        push_child(&mut self.children.borrow_mut(), state.clone());
        self.running.set(self.running.get() + 1);
        let group = self.clone();
        let parent = current_task();
        spawn_with(
            async move {
                let v = body.await;
                group.running.set(group.running.get() - 1);
                group.done.borrow_mut().push_back(v);
                if let Some(w) = group.waiter.borrow_mut().take() {
                    w.wake();
                }
            },
            state,
            Some(&parent),
        );
    }

    /// The next result in completion order; `None` when no child is left.
    fn next(self: &Rc<Self>) -> impl Future<Output = Option<T>> + use<T> {
        let group = self.clone();
        std::future::poll_fn(move |cx| {
            if let Some(v) = group.done.borrow_mut().pop_front() {
                return Poll::Ready(Some(v));
            }
            if group.running.get() == 0 {
                return Poll::Ready(None);
            }
            *group.waiter.borrow_mut() = Some(cx.waker().clone());
            Poll::Pending
        })
    }

    fn cancel_all(&self) {
        self.cancelled.set(true);
        let children: Vec<Rc<TaskState>> = self.children.borrow().clone();
        for c in children {
            c.cancel();
        }
    }

    fn is_empty(&self) -> bool {
        self.running.get() == 0 && self.done.borrow().is_empty()
    }
}

/// `withTaskGroup(of: T.self) { group in … }`: the group's handle (copies share the group).
pub struct TaskGroup<T: 'static> {
    inner: Rc<GroupInner<T>>,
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
        self.inner.cancelled.get() || is_cancelled()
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
    inner: Rc<GroupInner<Result<T, E>>>,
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
        self.inner.cancelled.get() || is_cancelled()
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

/// Swift `CancellationError`: thrown by `Task.checkCancellation()` and by a cancelled
/// `Task.sleep`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CancellationError;

impl std::fmt::Display for CancellationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CancellationError()")
    }
}

impl std::error::Error for CancellationError {}

impl CancellationError {
    /// `CancellationError()`: an operation that notices cancellation in its own way throws one.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        CancellationError
    }
}

impl crate::SwiftDescription for CancellationError {
    fn description(&self) -> String {
        "CancellationError()".into()
    }
}

/// `Task.isCancelled`
pub fn is_cancelled() -> bool {
    current_task().is_cancelled()
}

/// `try Task.checkCancellation()`
pub fn check_cancellation() -> Result<(), CancellationError> {
    if is_cancelled() { Err(CancellationError) } else { Ok(()) }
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

/// `try await Task.sleep(nanoseconds: n)`: resumes after `n` nanoseconds; throws
/// `CancellationError` (at once, or when cancelled while asleep) in a cancelled task.
pub fn sleep_ns(nanoseconds: u64) -> Sleep {
    Sleep { nanoseconds, deadline: None, live: Rc::new(Cell::new(true)) }
}

/// The future of [`sleep_ns`]. Its timer is dropped from the executor's consideration once the
/// sleep ends (or is cancelled), so a cancelled long sleep never delays the program.
pub struct Sleep {
    nanoseconds: u64,
    deadline: Option<Instant>,
    live: Rc<Cell<bool>>,
}

impl Future for Sleep {
    type Output = Result<(), CancellationError>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if current_task().is_cancelled() {
            self.live.set(false);
            return Poll::Ready(Err(CancellationError));
        }
        match self.deadline {
            Some(at) if Instant::now() >= at => {
                self.live.set(false);
                Poll::Ready(Ok(()))
            }
            Some(_) => Poll::Pending,
            None => {
                let at = Instant::now() + Duration::from_nanos(self.nanoseconds);
                self.deadline = Some(at);
                let ex = executor();
                let seq = ex.timer_seq.get();
                ex.timer_seq.set(seq + 1);
                ex.timers.borrow_mut().push(Reverse(Timer { at, seq, waker: cx.waker().clone(), live: self.live.clone() }));
                Poll::Pending
            }
        }
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        self.live.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    fn log() -> Rc<RefCell<Vec<String>>> {
        Rc::new(RefCell::new(vec![]))
    }

    #[test]
    fn block_on_returns_the_value() {
        assert_eq!(block_on(async { 6 * 7 }), 42);
    }

    #[test]
    fn spawned_tasks_run_fifo_and_interleave_at_yields() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            for name in ["a", "b"] {
                let l = l2.clone();
                spawn(
                    async move {
                        for i in 0..2 {
                            l.borrow_mut().push(format!("{name}{i}"));
                            yield_now().await;
                        }
                    },
                    None,
                );
            }
            l2.borrow_mut().push("main".into());
            for _ in 0..4 {
                yield_now().await;
            }
        });
        assert_eq!(*l.borrow(), ["main", "a0", "b0", "a1", "b1"]);
    }

    #[test]
    fn timers_fire_in_deadline_then_registration_order() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            for (name, ms) in [("slow", 3u64), ("fast", 1), ("tie1", 2), ("tie2", 2)] {
                let l = l2.clone();
                spawn(
                    async move {
                        sleep_ns(ms * 1_000_000).await.unwrap();
                        l.borrow_mut().push(name.into());
                    },
                    None,
                );
            }
            sleep_ns(5_000_000).await.unwrap();
        });
        assert_eq!(*l.borrow(), ["fast", "tie1", "tie2", "slow"]);
    }

    #[test]
    fn finished_children_are_pruned_and_live_ones_still_cancelled() {
        let parent = TaskState::default();
        let mut live = vec![];
        for i in 0..1000 {
            let c = Rc::new(TaskState::default());
            parent.add_child(c.clone());
            if i % 100 == 0 {
                live.push(c);
            }
        }
        // the finished children (held by nothing else) were dropped along the way
        assert!(parent.children.borrow().len() < 1000, "{}", parent.children.borrow().len());
        parent.cancel();
        assert!(live.iter().all(|c| c.is_cancelled()));
    }

    #[test]
    fn cancellation_reaches_children_and_wakes_sleepers() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            let parent = Rc::new(TaskState::default());
            let l3 = l2.clone();
            let child = spawn(
                async move {
                    let r = sleep_ns(60_000_000_000).await;
                    l3.borrow_mut().push(format!("{:?} {}", r, is_cancelled()));
                },
                Some(&parent),
            );
            yield_now().await;
            parent.cancel();
            assert!(child.is_cancelled());
            yield_now().await;
        });
        assert_eq!(*l.borrow(), ["Err(CancellationError) true"]);
    }

    #[test]
    fn cancelled_task_fails_check_and_sleep_at_once() {
        block_on(async {
            current_task().cancel();
            assert_eq!(check_cancellation(), Err(CancellationError));
            assert_eq!(sleep_ns(1).await, Err(CancellationError));
        });
    }

    #[test]
    #[should_panic(expected = "all tasks are suspended")]
    fn waiting_forever_traps() {
        block_on(std::future::pending::<()>());
    }

    #[test]
    fn unfinished_tasks_are_abandoned_when_main_returns() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            let l = l2.clone();
            spawn(
                async move {
                    yield_now().await;
                    l.borrow_mut().push("late".into());
                },
                None,
            );
        });
        assert!(l.borrow().is_empty());
        // and the executor is gone: a new one can start
        assert_eq!(block_on(async { 1 }), 1);
    }

    #[test]
    fn task_value_is_shared_by_every_reader() {
        let r = block_on(async {
            let t = Task::spawn(async { yield_now().await; 7 });
            let u = t.clone();
            t.value().await + u.value().await + t.value().await
        });
        assert_eq!(r, 21);
    }

    #[test]
    fn throwing_task_value_and_error() {
        block_on(async {
            let ok: Task<Result<i64, String>> = Task::spawn(async { Ok(1) });
            let bad: Task<Result<i64, String>> = Task::spawn(async { Err("boom".to_string()) });
            assert_eq!(ok.try_value().await, Ok(1));
            assert_eq!(ok.try_value().await, Ok(1));
            assert_eq!(bad.try_value().await, Err("boom".to_string()));
        });
    }

    #[test]
    fn cancelled_task_sees_the_flag_and_long_sleep_does_not_delay() {
        let start = Instant::now();
        let r = block_on(async {
            let t = Task::spawn(async {
                match sleep_ns(60_000_000_000).await {
                    Ok(()) => "slept",
                    Err(_) => if is_cancelled() { "cancelled" } else { "?" },
                }
            });
            yield_now().await;
            t.cancel();
            assert!(t.isCancelled());
            t.value().await
        });
        assert_eq!(r, "cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn children_are_cancelled_with_their_parent_but_unstructured_tasks_are_not() {
        let r = block_on(async {
            let outer = Task::spawn(async {
                let child = Task::spawn_child(async {
                    yield_now().await;
                    is_cancelled()
                });
                let loose = Task::spawn(async {
                    yield_now().await;
                    is_cancelled()
                });
                yield_now().await;
                (child.value().await, loose.value().await)
            });
            yield_now().await;
            outer.cancel();
            outer.value().await
        });
        assert_eq!(r, (true, false));
    }

    #[test]
    fn group_results_arrive_in_completion_order_and_the_body_waits_for_children() {
        let (order, sum) = block_on(async {
            with_task_group(async |group: TaskGroup<i64>| {
                for (n, ms) in [(1i64, 3u64), (2, 1), (3, 2)] {
                    group.addTask(async move {
                        sleep_ns(ms * 1_000_000).await.unwrap();
                        n
                    });
                }
                let first = group.next().await;
                group.addTask(async { 10 });
                let mut rest = vec![];
                while let Some(v) = group.next().await {
                    rest.push(v);
                }
                assert!(group.isEmpty());
                (first, rest.iter().sum::<i64>())
            })
            .await
        });
        assert_eq!(order, Some(2));
        assert_eq!(sum, 14);
    }

    #[test]
    fn throwing_group_error_cancels_the_other_children() {
        let r: Result<i64, String> = block_on(async {
            with_throwing_task_group(async |group: ThrowingTaskGroup<i64, String>| {
                group.addTask(async {
                    match sleep_ns(60_000_000_000).await {
                        Ok(()) => Ok(1),
                        Err(_) => Ok(-1),
                    }
                });
                group.addTask(async { Err("bad".to_string()) });
                let mut total = 0;
                while let Some(v) = group.next().await? {
                    total += v;
                }
                Ok(total)
            })
            .await
        });
        assert_eq!(r, Err("bad".to_string()));
    }

    #[test]
    fn cancel_all_reaches_running_and_later_children() {
        let r = block_on(async {
            with_task_group(async |group: TaskGroup<bool>| {
                group.addTask(async {
                    yield_now().await;
                    is_cancelled()
                });
                group.cancelAll();
                group.addTask(async { is_cancelled() });
                let mut all = vec![];
                while let Some(v) = group.next().await {
                    all.push(v);
                }
                all
            })
            .await
        });
        assert_eq!(r, vec![true, true]);
    }
}

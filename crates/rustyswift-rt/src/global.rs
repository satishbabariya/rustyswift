//! Top-level variables that functions use: global cells (#220).
//!
//! A top-level `var` (or a `let` that is not a constant) that some declaration names is a field
//! of one thread-local struct per module, `__tsG`, of type [`Global<T>`]. Its accessors mirror
//! [`crate::Field`], so the compiler lowers `counter += 1` exactly like a class property:
//! `{ let __h = 1; __tsG.counter.modify("counter", |__p| *__p += __h) }`.
//!
//! * **Initialization order.** A global of `main.swift` is set when its declaration runs in
//!   top-level code ([`Global::init`]). Using it before that traps. A global of another file is
//!   lazy: the first access runs its initializer function, once.
//! * **Exclusivity.** A read ([`Global::get`]) copies the value out and ends at once; a
//!   modification ([`Global::modify`]) holds the cell exclusively while it runs. An overlapping
//!   access traps, as Swift's dynamic enforcement does.
//! * **Threads.** The struct is thread-local. The thread that initializes the first global (the
//!   main thread, which runs top-level code) owns them all; another thread that uses one traps,
//!   rather than silently getting its own copy. In the threaded runtime (the `mt` feature,
//!   `--threads N`) the struct is a plain `static` and its cells are shared (`global/mt.rs`).
//! * **Exit.** A global's value is never destroyed when the program ends, as in Swift. A value
//!   replaced by an assignment is dropped at once.

#[cfg(not(feature = "mt"))]
use std::cell::{Ref, RefCell, RefMut};
#[cfg(not(feature = "mt"))]
use std::mem::ManuallyDrop;
#[cfg(not(feature = "mt"))]
use std::sync::OnceLock;
#[cfg(not(feature = "mt"))]
use std::thread::ThreadId;

// The threaded runtime's cells (`--threads N`): a plain `static` of them is shared by every worker.
#[cfg(feature = "mt")]
mod mt;
#[cfg(feature = "mt")]
pub use mt::Global;

#[cfg(not(feature = "mt"))]
/// The thread that ran the first global initialization: the main thread.
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

#[cfg(not(feature = "mt"))]
enum State<T> {
    Uninit,
    /// A lazy global whose initializer is running.
    Initializing,
    Init(ManuallyDrop<T>),
}

#[cfg(not(feature = "mt"))]
/// One global variable. See the module documentation.
pub struct Global<T> {
    cell: RefCell<State<T>>,
    lazy: Option<fn() -> T>,
}

#[cfg(not(feature = "mt"))]
impl<T> Global<T> {
    /// A global of `main.swift`, set by its declaration ([`Global::init`]).
    pub const fn new() -> Self {
        Global {
            cell: RefCell::new(State::Uninit),
            lazy: None,
        }
    }

    /// A global of another file: `init` runs on first use.
    pub const fn lazy(init: fn() -> T) -> Self {
        Global {
            cell: RefCell::new(State::Uninit),
            lazy: Some(init),
        }
    }

    /// The declaration ran: `var counter = 0` → `__G.counter.init("counter", 0)`.
    #[track_caller]
    pub fn init(&self, at: &'static str, value: T) {
        Self::claim_thread(at);
        let mut s = self.exclusive(at);
        if matches!(*s, State::Init(_)) {
            panic!("Fatal error: global variable '{at}' initialized twice");
        }
        *s = State::Init(ManuallyDrop::new(value));
    }

    /// The first initialization records the main thread; one on another thread traps.
    #[track_caller]
    fn claim_thread(at: &'static str) {
        let me = std::thread::current().id();
        if *MAIN_THREAD.get_or_init(|| me) != me {
            Self::other_thread(at)
        }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn other_thread(at: &'static str) -> ! {
        panic!("Fatal error: global variable '{at}' used from a thread other than the main thread")
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn uninit(&self, at: &'static str) -> ! {
        match MAIN_THREAD.get() {
            Some(main) if *main != std::thread::current().id() => Self::other_thread(at),
            _ => panic!("Fatal error: global variable '{at}' used before its declaration ran"),
        }
    }

    /// Runs a lazy initializer if the value is not there yet; traps for an eager one. The
    /// common case (the value is there, or an access is in progress) is inlined at each use.
    #[track_caller]
    #[inline]
    fn ensure(&self, at: &'static str) {
        if let Ok(s) = self.cell.try_borrow()
            && !matches!(*s, State::Init(_)) {
                drop(s);
                self.ensure_slow(at);
            }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn ensure_slow(&self, at: &'static str) {
        let state = match self.cell.try_borrow() {
            Ok(s) => match *s {
                State::Init(_) => return,
                State::Initializing => 1,
                State::Uninit => 0,
            },
            // an access is in progress, so the value is there
            Err(_) => return,
        };
        if state == 1 {
            panic!("Fatal error: global variable '{at}' is used by its own initializer");
        }
        let Some(init) = self.lazy else { self.uninit(at) };
        Self::claim_thread(at);
        *self.cell.borrow_mut() = State::Initializing;
        let v = init();
        *self.cell.borrow_mut() = State::Init(ManuallyDrop::new(v));
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn conflict(&self, at: &'static str, modification: bool) -> ! {
        let previous = if !modification || self.cell.try_borrow().is_err() { "a modification" } else { "a read" };
        let current = if modification { "a modification" } else { "a read" };
        panic!(
            "Simultaneous accesses to {at}, but modification requires exclusive access. \
             Previous access ({previous}), current access ({current}). Fatal access conflict detected."
        )
    }

    #[track_caller]
    #[inline]
    fn shared(&self, at: &'static str) -> Ref<'_, T> {
        self.ensure(at);
        match self.cell.try_borrow() {
            Ok(r) => Ref::map(r, |s| match s {
                State::Init(v) => &**v,
                _ => unreachable!(),
            }),
            Err(_) => self.conflict(at, false),
        }
    }

    #[track_caller]
    #[inline]
    fn exclusive(&self, at: &'static str) -> RefMut<'_, State<T>> {
        match self.cell.try_borrow_mut() {
            Ok(r) => r,
            Err(_) => self.conflict(at, true),
        }
    }

    #[track_caller]
    #[inline]
    fn value_mut(&self, at: &'static str) -> RefMut<'_, T> {
        self.ensure(at);
        RefMut::map(self.exclusive(at), |s| match s {
            State::Init(v) => &mut **v,
            _ => unreachable!(),
        })
    }

    /// An instantaneous read: a copy of the value.
    #[track_caller]
    #[inline]
    pub fn get(&self, at: &'static str) -> T
    where
        T: Clone,
    {
        self.shared(at).clone()
    }

    /// An instantaneous assignment; the old value is dropped after the access ends.
    #[track_caller]
    #[inline]
    pub fn set(&self, at: &'static str, value: T) {
        drop(self.replace(at, value));
    }

    /// Assigns and returns the old value.
    #[track_caller]
    #[inline]
    pub fn replace(&self, at: &'static str, value: T) -> T {
        let mut slot = self.value_mut(at);
        std::mem::replace(&mut *slot, value)
    }

    /// A read access that lasts for `f` (a projection that runs no user code).
    #[track_caller]
    #[inline]
    pub fn read<R>(&self, at: &'static str, f: impl FnOnce(&T) -> R) -> R {
        f(&self.shared(at))
    }

    /// A modify access that lasts for `f`: compound assignment, a mutating method, `&global`.
    #[track_caller]
    #[inline]
    pub fn modify<R>(&self, at: &'static str, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.value_mut(at))
    }
}

#[cfg(not(feature = "mt"))]
impl<T> Default for Global<T> {
    fn default() -> Self {
        Global::new()
    }
}

/// The end of `main.swift`'s top-level code: the program exits without destroying the values
/// its top-level code made, which Swift keeps as globals for the program's life (an object's
/// `deinit` does not run), once standard output is flushed.
#[inline]
pub fn ts_exit_top_level() -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(0)
}

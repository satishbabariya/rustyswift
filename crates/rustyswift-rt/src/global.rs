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
//!   rather than silently getting its own copy.
//! * **Exit.** A global's value is never destroyed when the program ends, as in Swift. A value
//!   replaced by an assignment is dropped at once.

use std::cell::{Ref, RefCell, RefMut};
use std::mem::ManuallyDrop;
use std::sync::OnceLock;
use std::thread::ThreadId;

/// The thread that ran the first global initialization: the main thread.
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

enum State<T> {
    Uninit,
    /// A lazy global whose initializer is running.
    Initializing,
    Init(ManuallyDrop<T>),
}

/// Threaded runtime: may each thread have its own copy of a constant of this type? Only when it
/// is `Send + Sync`: a class object (`Rc`) or an actor stays on the main thread, where its one
/// identity lives.
#[cfg(feature = "mt")]
trait PerThread {
    fn per_thread() -> bool;
}

#[cfg(feature = "mt")]
impl<T> PerThread for T {
    default fn per_thread() -> bool {
        false
    }
}

#[cfg(feature = "mt")]
impl<T: Send + Sync> PerThread for T {
    fn per_thread() -> bool {
        true
    }
}

/// One global variable. See the module documentation.
pub struct Global<T> {
    cell: RefCell<State<T>>,
    lazy: Option<fn() -> T>,
    /// threaded runtime: a lazy constant (`static let`, a `let` of another file), which every
    /// thread initializes for itself ([`Global::lazy_let`])
    #[cfg(feature = "mt")]
    any_thread: bool,
}

impl<T> Global<T> {
    /// A global of `main.swift`, set by its declaration ([`Global::init`]).
    pub const fn new() -> Self {
        Global {
            cell: RefCell::new(State::Uninit),
            lazy: None,
            #[cfg(feature = "mt")]
            any_thread: false,
        }
    }

    /// A global of another file: `init` runs on first use.
    pub const fn lazy(init: fn() -> T) -> Self {
        Global {
            cell: RefCell::new(State::Uninit),
            lazy: Some(init),
            #[cfg(feature = "mt")]
            any_thread: false,
        }
    }

    /// Threaded runtime (`--threads N`): a lazy constant. A task on another worker that reads it
    /// gets that thread's own copy, initialized there on first use (the same value, since it is
    /// never assigned), where a variable would trap. Only a `Send + Sync` value is copied so; a
    /// class object or an actor still belongs to the main thread.
    #[cfg(feature = "mt")]
    pub const fn lazy_let(init: fn() -> T) -> Self {
        Global { cell: RefCell::new(State::Uninit), lazy: Some(init), any_thread: true }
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
        if let Ok(s) = self.cell.try_borrow() {
            if !matches!(*s, State::Init(_)) {
                drop(s);
                self.ensure_slow(at);
            }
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
        #[cfg(feature = "mt")]
        if !(self.any_thread && <T as PerThread>::per_thread()) {
            Self::claim_thread(at);
        }
        #[cfg(not(feature = "mt"))]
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

impl<T> Default for Global<T> {
    fn default() -> Self {
        Global::new()
    }
}

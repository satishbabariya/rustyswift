//! Global cells in threaded mode (`--threads N`; docs/design/proposals/multithreaded-concurrency.md
//! §3, stage 4): the module's struct of cells is a plain `static`, shared by every worker, so a
//! [`Global<T>`] is `Sync` for every `T`.
//!
//! * **A `Send + Sync` value** (decided per type by specialization, when the program is compiled)
//!   is shared: one value for the whole process, behind a `RwLock` that is only ever *tried*. A
//!   global isolated to a global actor is only reached while that actor's turn is held, so its
//!   lock is never contended; one that is not (Swift 6 rejects such a `var`, Swift 5 lets it
//!   race) traps on an overlapping access instead of racing. A global `let` of an actor or a
//!   Sendable class is one object for every thread.
//! * **Any other value** (a class object, a closure) stays with the thread that set it, the main
//!   thread, as every global does in the default runtime: another thread that uses it traps.
//!
//! Initialization, exclusivity and the trap messages are those of the default runtime.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock, RwLock, TryLockError};
use std::thread::ThreadId;

/// Where an initialized global's value is.
enum Value {
    /// a `Send + Sync` value, shared by every thread (never dropped, as in Swift)
    Shared(RwLock<ManuallyDrop<Box<dyn Any + Send + Sync>>>),
    /// a value of another type, kept by this thread ([`LOCAL`])
    Local(ThreadId),
}

/// The initialization of a global.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Init {
    Uninit,
    /// a lazy global whose initializer is running on this thread
    Running(ThreadId),
}

thread_local! {
    /// The values of the globals this thread keeps (types that are not `Send + Sync`), by the
    /// address of their `Global` (a `static`'s field, so unique and fixed).
    static LOCAL: RefCell<HashMap<usize, Rc<dyn Any>>> = RefCell::new(HashMap::new());
}

/// Shares a value between threads when its type allows it.
trait Share: Sized {
    fn share(self) -> Result<Box<dyn Any + Send + Sync>, Self>;
}

impl<T: 'static> Share for T {
    default fn share(self) -> Result<Box<dyn Any + Send + Sync>, Self> {
        Err(self)
    }
}

impl<T: Send + Sync + 'static> Share for T {
    fn share(self) -> Result<Box<dyn Any + Send + Sync>, Self> {
        Ok(Box::new(self))
    }
}

/// One global variable. See the module documentation.
pub struct Global<T> {
    value: OnceLock<Value>,
    init: Mutex<Init>,
    lazy: Option<fn() -> T>,
    _t: PhantomData<fn() -> T>,
}

impl<T> Global<T> {
    /// A global of `main.swift`, set by its declaration ([`Global::init`]).
    pub const fn new() -> Self {
        Global { value: OnceLock::new(), init: Mutex::new(Init::Uninit), lazy: None, _t: PhantomData }
    }

    /// A global of another file: `init` runs on first use, once for the process.
    pub const fn lazy(init: fn() -> T) -> Self {
        Global { value: OnceLock::new(), init: Mutex::new(Init::Uninit), lazy: Some(init), _t: PhantomData }
    }

    /// A lazy constant (`static let`, a `let` of another file): the same as [`Global::lazy`]; a
    /// `Send + Sync` value is one value for every thread.
    pub const fn lazy_let(init: fn() -> T) -> Self {
        Self::lazy(init)
    }
}

/// A global's value is never destroyed, as in Swift (a `static`'s never is; this is for a
/// `Global` that is not one).
impl<T> Drop for Global<T> {
    fn drop(&mut self) {
        if let Some(Value::Local(_)) = self.value.get() {
            let key = self as *const Self as usize;
            let kept = LOCAL.try_with(|m| m.borrow_mut().remove(&key)).ok().flatten();
            std::mem::forget(kept);
        }
    }
}

impl<T> Default for Global<T> {
    fn default() -> Self {
        Global::new()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<T: 'static> Global<T> {
    fn key(&self) -> usize {
        self as *const Self as usize
    }

    /// Stores the first value.
    fn place(&self, value: T) {
        let v = match value.share() {
            Ok(b) => Value::Shared(RwLock::new(ManuallyDrop::new(b))),
            Err(value) => {
                let cell: Rc<dyn Any> = Rc::new(RefCell::new(value));
                LOCAL.with(|m| m.borrow_mut().insert(self.key(), cell));
                Value::Local(std::thread::current().id())
            }
        };
        if self.value.set(v).is_err() {
            unreachable!("a global is initialized once");
        }
    }

    /// The declaration ran: `var counter = 0` → `__G.counter.init("counter", 0)`.
    #[track_caller]
    pub fn init(&self, at: &'static str, value: T) {
        let _g = lock(&self.init);
        if self.value.get().is_some() {
            panic!("Fatal error: global variable '{at}' initialized twice");
        }
        self.place(value);
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn other_thread(at: &'static str) -> ! {
        panic!("Fatal error: global variable '{at}' used from a thread other than the main thread")
    }

    /// The value, initializing a lazy global first.
    #[track_caller]
    #[inline]
    fn value(&self, at: &'static str) -> &Value {
        match self.value.get() {
            Some(v) => v,
            None => self.ensure_slow(at),
        }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn ensure_slow(&self, at: &'static str) -> &Value {
        let me = std::thread::current().id();
        loop {
            let mut s = lock(&self.init);
            if let Some(v) = self.value.get() {
                return v;
            }
            match *s {
                Init::Running(t) if t == me => panic!("Fatal error: global variable '{at}' is used by its own initializer"),
                Init::Running(_) => {
                    // another thread runs the initializer: wait for its value
                    drop(s);
                    std::thread::yield_now();
                }
                Init::Uninit => {
                    let Some(init) = self.lazy else { panic!("Fatal error: global variable '{at}' used before its declaration ran") };
                    *s = Init::Running(me);
                    drop(s);
                    let v = init();
                    let mut s = lock(&self.init);
                    self.place(v);
                    *s = Init::Uninit;
                    drop(s);
                    return self.value.get().expect("set");
                }
            }
        }
    }

    /// This thread's cell of a value it keeps.
    #[track_caller]
    fn local(&self, at: &'static str, owner: ThreadId) -> Rc<RefCell<T>> {
        if owner != std::thread::current().id() {
            Self::other_thread(at)
        }
        let any = LOCAL.with(|m| m.borrow().get(&self.key()).cloned()).expect("a kept global");
        any.downcast::<RefCell<T>>().unwrap_or_else(|_| unreachable!("a global's type"))
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn conflict(at: &'static str, modification: bool, previous_read: bool) -> ! {
        let previous = if modification && previous_read { "a read" } else { "a modification" };
        let current = if modification { "a modification" } else { "a read" };
        panic!(
            "Simultaneous accesses to {at}, but modification requires exclusive access. \
             Previous access ({previous}), current access ({current}). Fatal access conflict detected."
        )
    }

    /// A read access that lasts for `f` (a projection that runs no user code).
    #[track_caller]
    #[inline]
    pub fn read<R>(&self, at: &'static str, f: impl FnOnce(&T) -> R) -> R {
        match self.value(at) {
            Value::Shared(l) => {
                let g = match l.try_read() {
                    Ok(g) => g,
                    Err(TryLockError::Poisoned(p)) => p.into_inner(),
                    Err(TryLockError::WouldBlock) => Self::conflict(at, false, false),
                };
                f(g.downcast_ref::<T>().expect("a global's type"))
            }
            Value::Local(owner) => {
                let cell = self.local(at, *owner);
                let g = match cell.try_borrow() {
                    Ok(g) => g,
                    Err(_) => Self::conflict(at, false, false),
                };
                f(&g)
            }
        }
    }

    /// A modify access that lasts for `f`: compound assignment, a mutating method, `&global`.
    #[track_caller]
    #[inline]
    pub fn modify<R>(&self, at: &'static str, f: impl FnOnce(&mut T) -> R) -> R {
        match self.value(at) {
            Value::Shared(l) => {
                let mut g = match l.try_write() {
                    Ok(g) => g,
                    Err(TryLockError::Poisoned(p)) => p.into_inner(),
                    Err(TryLockError::WouldBlock) => Self::conflict(at, true, !matches!(l.try_read(), Err(TryLockError::WouldBlock))),
                };
                f(g.downcast_mut::<T>().expect("a global's type"))
            }
            Value::Local(owner) => {
                let cell = self.local(at, *owner);
                let mut g = match cell.try_borrow_mut() {
                    Ok(g) => g,
                    Err(_) => Self::conflict(at, true, cell.try_borrow().is_ok()),
                };
                f(&mut g)
            }
        }
    }

    /// An instantaneous read: a copy of the value.
    #[track_caller]
    #[inline]
    pub fn get(&self, at: &'static str) -> T
    where
        T: Clone,
    {
        self.read(at, T::clone)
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
        self.modify(at, |slot| std::mem::replace(slot, value))
    }
}

#[cfg(test)]
mod tests {
    use super::Global;
    use std::rc::Rc;
    use std::sync::Arc;

    static N: Global<i64> = Global::new();
    static L: Global<Arc<i64>> = Global::lazy_let(|| Arc::new(7));
    static K: Global<Rc<i64>> = Global::lazy(|| Rc::new(1));

    #[test]
    fn shared_values_are_one_value_for_every_thread() {
        N.init("n", 1);
        N.modify("n", |v| *v += 1);
        let a = L.get("l");
        let (n, b) = std::thread::spawn(|| (N.get("n"), L.get("l"))).join().unwrap();
        assert_eq!(n, 2);
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn kept_values_trap_on_another_thread() {
        assert_eq!(*K.get("k"), 1);
        let r = std::thread::spawn(|| std::panic::catch_unwind(|| *K.get("k")).is_err()).join().unwrap();
        assert!(r);
    }

    #[test]
    #[should_panic(expected = "Simultaneous accesses to m")]
    fn overlapping_accesses_trap() {
        static M: Global<i64> = Global::lazy(|| 0);
        M.modify("m", |_| M.get("m"));
    }

    #[test]
    fn is_sync() {
        fn check<T: Sync>() {}
        check::<Global<Rc<String>>>();
    }
}

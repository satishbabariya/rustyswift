//! Error handling hooks: `catch` patterns over untyped errors, and `try` at the top level.
//!
//! A `catch E.bad(let n)` clause must work whether the `do` body threw a typed `E`
//! (`throws(E)`) or an untyped `Box<dyn Error>` (`throws`). The compiler emits
//! `(&::rustyswift_rt::Catch::<_, E>::new(err)).ts_catch()`, which is `Ok(e)` when the error is
//! an `E` and `Err(rest)` otherwise, and matches `Ok(pattern)`. The remaining error is turned
//! back into the `do`'s error with [`ts_uncatch`].
use std::cell::Cell;
use std::error::Error;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::rc::Rc;

/// A Swift `any Error` value (a variable, property, parameter, `Result` payload or element of
/// type `Error`): a shared reference to the error, so it can be copied as in Swift. Throwing
/// still carries a `Box<dyn Error>`; a caught error becomes a `SwiftError`
/// ([`SwiftError::from_box`]) and goes back into a box when thrown again (`From`, through its
/// `Error` impl). Casts and `catch` clauses look through it ([`ts_err_ref`]).
#[derive(Clone)]
pub struct SwiftError(Rc<Box<dyn Error>>);

impl SwiftError {
    /// A concrete error as an `any Error` value.
    pub fn new<E: Error + 'static>(e: E) -> Self {
        Self::from_box(Box::new(e))
    }
    /// A thrown (boxed) error as an `any Error` value; a box holding one already is unwrapped.
    pub fn from_box(b: Box<dyn Error>) -> Self {
        match b.downcast::<SwiftError>() {
            Ok(s) => *s,
            Err(b) => SwiftError(Rc::new(b)),
        }
    }
    /// The error it holds.
    pub fn get(&self) -> &(dyn Error + 'static) {
        &**self.0
    }
    /// The error as a thrown box: the original box when this is the only reference to it.
    pub fn into_box(self) -> Box<dyn Error> {
        match Rc::try_unwrap(self.0) {
            Ok(b) => b,
            Err(rc) => Box::new(SwiftError(rc)),
        }
    }
}

impl std::ops::Deref for SwiftError {
    type Target = dyn Error + 'static;
    fn deref(&self) -> &Self::Target {
        self.get()
    }
}

impl From<Box<dyn Error>> for SwiftError {
    fn from(b: Box<dyn Error>) -> Self {
        Self::from_box(b)
    }
}

impl Debug for SwiftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self.get(), f)
    }
}

impl std::fmt::Display for SwiftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.get(), f)
    }
}

impl Error for SwiftError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.get().source()
    }
}

/// The error an `any Error` holds, through any [`SwiftError`] wrapping it (an error caught,
/// stored and thrown again).
pub fn ts_err_ref<'a>(mut e: &'a (dyn Error + 'static)) -> &'a (dyn Error + 'static) {
    while let Some(s) = e.downcast_ref::<SwiftError>() {
        e = s.get();
    }
    e
}

/// A copy of a value when its type can be copied (`Clone`): how a `catch let e as E` takes an
/// `E` out of an error that is also stored elsewhere.
trait MaybeClone: Sized {
    fn ts_maybe_clone(&self) -> Option<Self>;
}
impl<T> MaybeClone for T {
    default fn ts_maybe_clone(&self) -> Option<Self> {
        None
    }
}
impl<T: Clone> MaybeClone for T {
    fn ts_maybe_clone(&self) -> Option<Self> {
        Some(self.clone())
    }
}

/// An error value being matched against the catch clauses for error type `E`.
pub struct Catch<T, E>(Cell<Option<T>>, PhantomData<E>);

impl<T, E> Catch<T, E> {
    pub fn new(v: T) -> Self {
        Catch(Cell::new(Some(v)), PhantomData)
    }
    fn take(&self) -> T {
        self.0.take().expect("error already taken")
    }
}

/// The error is already an `E` (typed `throws(E)`).
pub trait CatchSame<E> {
    fn ts_catch(&self) -> Result<E, E>;
}
impl<E> CatchSame<E> for &Catch<E, E> {
    fn ts_catch(&self) -> Result<E, E> {
        Ok(self.take())
    }
}

/// The error is untyped (`Box<dyn Error>`): downcast it to `E`.
pub trait CatchDyn<E> {
    fn ts_catch(&self) -> Result<E, Box<dyn Error>>;
}
impl<E: Error + 'static> CatchDyn<E> for Catch<Box<dyn Error>, E> {
    fn ts_catch(&self) -> Result<E, Box<dyn Error>> {
        let b = self.take();
        if !b.is::<SwiftError>() {
            return b.downcast::<E>().map(|b| *b);
        }
        // an error caught, stored and thrown again: the original box when it is not shared,
        // else a copy of the `E` it holds
        let s = SwiftError::from_box(b);
        match Rc::try_unwrap(s.0) {
            Ok(inner) => Catch::<Box<dyn Error>, E>::new(inner).ts_catch(),
            Err(rc) => match ts_err_ref(&**rc).downcast_ref::<E>().and_then(|e| e.ts_maybe_clone()) {
                Some(e) => Ok(e),
                None => Err(Box::new(SwiftError(rc))),
            },
        }
    }
}

/// A stored `any Error` (`switch error { case E.x: … }`): as its thrown box.
impl<E: Error + 'static> CatchDyn<E> for Catch<SwiftError, E> {
    fn ts_catch(&self) -> Result<E, Box<dyn Error>> {
        Catch::<Box<dyn Error>, E>::new(self.take().into_box()).ts_catch()
    }
}

/// `catch let e as E` on an untyped error that holds an `E` (checked first with
/// `ts_err_ref(&*err).is::<E>()`): the `E`.
#[track_caller]
pub fn ts_error_take<E: Error + 'static>(err: Box<dyn Error>) -> E {
    match Catch::<Box<dyn Error>, E>::new(err).ts_catch() {
        Ok(e) => e,
        Err(_) => crate::functions::_trap("Fatal error: an error shared by several values cannot be taken out as a type that cannot be copied"),
    }
}

/// The error a `Catch` did not match, as the `do`'s error type again.
pub fn ts_uncatch<E: Into<R>, R>(r: Result<E, R>) -> R {
    match r {
        Ok(e) => e.into(),
        Err(r) => r,
    }
}

/// `try f()` in top-level code: an error ends the program, as in Swift.
#[track_caller]
pub fn ts_try_top<T, E: Debug>(r: Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => crate::functions::_trap(format!("Fatal error: Error raised at top level: {e:?}")),
    }
}

/// An error that no `catch` clause matched, in code that cannot throw it further.
#[track_caller]
pub fn ts_unhandled<E: Debug>(e: E) -> ! {
    crate::functions::_trap(format!("Fatal error: Error raised at top level: {e:?}"))
}

/// Swift `Result(catching:)` / `Result { try … }`: runs the throwing closure and keeps its
/// outcome. The error type is untyped (`any Error`), as in Swift for an untyped `throws` body.
pub fn ts_result_catching<T>(body: impl FnOnce() -> Result<T, Box<dyn Error>>) -> Result<T, SwiftError> {
    body().map_err(SwiftError::from_box)
}

/// `error as? T` on an `any Error` for a concrete error type `T` (a program type, or a Rust one
/// such as `std.io.Error`): the error downcast to `T` ([`ErrorCast::ts_get`] or
/// [`ErrorCastRef::ts_get`]).
pub struct ErrorCast<'a, T>(pub Option<&'a T>);

pub fn ts_error_cast<'a, T: Error + 'static>(e: &'a (dyn Error + 'static)) -> ErrorCast<'a, T> {
    ErrorCast(ts_err_ref(e).downcast_ref::<T>())
}

/// A copyable error type: the cast is a copy of the error (`Option<T>`).
pub trait ErrorCastClone<T> {
    fn ts_get(&self) -> Option<T>;
}
impl<T: Clone> ErrorCastClone<T> for ErrorCast<'_, T> {
    fn ts_get(&self) -> Option<T> {
        self.0.cloned()
    }
}

/// An error type that cannot be copied (`std.io.Error`): the cast borrows the error
/// (`Option<&T>`), which works for reading it (`e.kind()`, printing).
pub trait ErrorCastRef<'a, T> {
    fn ts_get(&self) -> Option<&'a T>;
}
impl<'a, T> ErrorCastRef<'a, T> for &ErrorCast<'a, T> {
    fn ts_get(&self) -> Option<&'a T> {
        self.0
    }
}

// ── throwing closures passed to collection algorithms (`try xs.map { try f($0) }`)
//
// The closure returns a `Result`; an adapter turns it into what the algorithm expects, records the
// first error in a slot and stops calling the closure after it. `ts_try_run` gives the slot and
// turns a recorded error into the call's error.

/// The error type of an untyped `throws`.
pub type AnyError = Box<dyn std::error::Error>;

thread_local! {
    /// The runtime's thread-local state.
    static TS_LOCALS: TsLocals = const { TsLocals { stopped: std::cell::Cell::new(false), opened: std::cell::Cell::new(std::ptr::null_mut()) } };
}

/// The runtime's thread-local state (one thread-local, so that the runtime keeps its own code).
pub(crate) struct TsLocals {
    /// Set when an adapter records an error: the sequence algorithms stop taking elements, so an
    /// iterator is not drained (or, when endless, run forever) after the error.
    stopped: std::cell::Cell<bool>,
    /// (`opened`) The values of the existentials opened for the calls in progress, innermost
    /// last: allocated on first use and never freed.
    pub(crate) opened: std::cell::Cell<*mut Vec<Box<dyn std::any::Any>>>,
}

/// This thread's runtime state.
#[inline]
pub(crate) fn ts_locals<R>(f: impl FnOnce(&TsLocals) -> R) -> R {
    TS_LOCALS.with(f)
}

/// Has a throwing closure of the running algorithm thrown?
#[inline]
pub fn ts_try_stopped() -> bool {
    TS_LOCALS.with(|s| s.stopped.get())
}

/// `it`'s elements until a throwing closure throws; the next element is not taken.
#[inline]
pub fn ts_until_stopped<I: Iterator>(mut it: I) -> impl Iterator<Item = I::Item> {
    std::iter::from_fn(move || if ts_try_stopped() { None } else { it.next() })
}

/// Runs `body` with an empty error slot: `Err` with the error an adapter recorded, if any.
pub fn ts_try_run<R>(body: impl FnOnce(&mut Option<AnyError>) -> R) -> Result<R, AnyError> {
    let mut slot = None;
    let outer = TS_LOCALS.with(|s| s.stopped.replace(false));
    let r = body(&mut slot);
    TS_LOCALS.with(|s| s.stopped.set(outer));
    match slot {
        Some(e) => Err(e),
        None => Ok(r),
    }
}

// Each adapter is called once per element, from a closure the lowering writes around the
// user's closure (`|a| ts_try_val(slot, a, |x| …)`): passing the element first lets rustc infer
// the closure's parameter type from the algorithm.

/// `map`: the closure's value, or `None` once an error is recorded (`ts_try_unwrap_all` drops them).
pub fn ts_try_val<A, U>(slot: &mut Option<AnyError>, a: A, f: impl FnOnce(A) -> Result<U, AnyError>) -> Option<U> {
    if slot.is_some() {
        return None;
    }
    match f(a) {
        Ok(u) => Some(u),
        Err(e) => {
            *slot = Some(e);
            TS_LOCALS.with(|s| s.stopped.set(true));
            None
        }
    }
}

/// `compactMap`: the closure's optional, or `None` once an error is recorded.
pub fn ts_try_opt<A, U>(slot: &mut Option<AnyError>, a: A, f: impl FnOnce(A) -> Result<Option<U>, AnyError>) -> Option<U> {
    ts_try_val(slot, a, f).flatten()
}

/// `forEach`.
pub fn ts_try_unit<A>(slot: &mut Option<AnyError>, a: A, f: impl FnOnce(A) -> Result<(), AnyError>) {
    ts_try_val(slot, a, f);
}

/// `filter`, `allSatisfy`, `contains(where:)`, `first(where:)`: after an error, `stop` (the
/// answer that ends the algorithm early: `true` for `contains`, `false` for `allSatisfy`).
pub fn ts_try_pred<A>(slot: &mut Option<AnyError>, a: A, f: impl FnOnce(A) -> Result<bool, AnyError>, stop: bool) -> bool {
    ts_try_val(slot, a, f).unwrap_or(stop)
}

/// `map`'s values once no error was recorded: every one is there.
pub fn ts_try_unwrap_all<U>(v: Vec<Option<U>>) -> Vec<U> {
    v.into_iter().flatten().collect()
}

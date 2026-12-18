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
        self.take().downcast::<E>().map(|b| *b)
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
        Err(e) => crate::functions::fatalError(format!("Error raised at top level: {e:?}")),
    }
}

/// An error that no `catch` clause matched, in code that cannot throw it further.
#[track_caller]
pub fn ts_unhandled<E: Debug>(e: E) -> ! {
    crate::functions::fatalError(format!("Error raised at top level: {e:?}"))
}

/// Swift `Result(catching:)` / `Result { try … }`: runs the throwing closure and keeps its
/// outcome. The error type is untyped (`any Error`), as in Swift for an untyped `throws` body.
pub fn ts_result_catching<T>(body: impl FnOnce() -> Result<T, Box<dyn Error>>) -> Result<T, Box<dyn Error>> {
    body()
}

/// `error as? T` on an `any Error` for a concrete error type `T` (a program type, or a Rust one
/// such as `std.io.Error`): the error downcast to `T` ([`ErrorCast::ts_get`] or
/// [`ErrorCastRef::ts_get`]).
pub struct ErrorCast<'a, T>(pub Option<&'a T>);

pub fn ts_error_cast<'a, T: Error + 'static>(e: &'a (dyn Error + 'static)) -> ErrorCast<'a, T> {
    ErrorCast(e.downcast_ref::<T>())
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
    /// Set when an adapter records an error: the sequence algorithms stop taking elements, so an
    /// iterator is not drained (or, when endless, run forever) after the error.
    static TRY_STOPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Has a throwing closure of the running algorithm thrown?
#[inline]
pub fn ts_try_stopped() -> bool {
    TRY_STOPPED.with(|s| s.get())
}

/// `it`'s elements until a throwing closure throws; the next element is not taken.
#[inline]
pub fn ts_until_stopped<I: Iterator>(mut it: I) -> impl Iterator<Item = I::Item> {
    std::iter::from_fn(move || if ts_try_stopped() { None } else { it.next() })
}

/// Runs `body` with an empty error slot: `Err` with the error an adapter recorded, if any.
pub fn ts_try_run<R>(body: impl FnOnce(&mut Option<AnyError>) -> R) -> Result<R, AnyError> {
    let mut slot = None;
    let outer = TRY_STOPPED.with(|s| s.replace(false));
    let r = body(&mut slot);
    TRY_STOPPED.with(|s| s.set(outer));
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
            TRY_STOPPED.with(|s| s.set(true));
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

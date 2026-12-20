//! Storing a closure value that the compiler holds as `impl FnMut` (a function's returned
//! closure, an `@escaping` parameter) where Swift stores it: a variable, property, array element
//! or dictionary value, which rustyswift represents as `Rc<dyn Fn>` (Swift closures are reference
//! types). `ts_shared_fn<N>(f)` moves `f` into a `RefCell` and returns a shared closure that
//! calls it, so the closure keeps any state it captured, as in Swift. A closure that calls itself
//! again while it is running traps with Swift's exclusivity message.

use std::cell::RefCell;
use std::rc::Rc;

#[track_caller]
fn conflict() -> ! {
    panic!("Simultaneous accesses to a closure, but modification requires exclusive access. Fatal access conflict detected.")
}

macro_rules! shared_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Store an `FnMut` closure as a shared `Rc<dyn Fn>` (see the module docs).
        pub fn $name<$($t: 'static,)* R: 'static, F: FnMut($($t),*) -> R + 'static>(f: F) -> Rc<dyn Fn($($t),*) -> R> {
            let cell = RefCell::new(f);
            Rc::new(move |$($a: $t),*| match cell.try_borrow_mut() {
                Ok(mut f) => f($($a),*),
                Err(_) => conflict(),
            })
        }
    };
}

shared_fn!(ts_shared_fn0,);
shared_fn!(ts_shared_fn1, a: A);
shared_fn!(ts_shared_fn2, a: A, b: B);
shared_fn!(ts_shared_fn3, a: A, b: B, c: C);
shared_fn!(ts_shared_fn4, a: A, b: B, c: C, d: D);
shared_fn!(ts_shared_fn5, a: A, b: B, c: C, d: D, e: E);
shared_fn!(ts_shared_fn6, a: A, b: B, c: C, d: D, e: E, g: G);

/// A shared `async` closure: what `ts_shared_fn<N>` is for an `@escaping` async function
/// parameter that several tasks call (`group.addTask { await transform(x) }`). The parameter is
/// an `AsyncFn` (an escaping async closure, like a `@Sendable` one, does not mutate what it
/// captured), so the calls may overlap: each one is a boxed future that holds the closure.
/// The parameter is `impl AsyncFn` rather than `AsyncFnMut` exactly when it is shared.
/// The future a stored async closure returns: a Swift value of type `(A) async -> R` is an
/// `Rc<dyn Fn(A) -> AsyncFnFuture<R>>`, called as `f(a).await`.
pub type AsyncFnFuture<R> = std::pin::Pin<Box<dyn std::future::Future<Output = R>>>;

macro_rules! shared_async_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Store an `AsyncFn` closure as a shared closure returning a boxed future.
        pub fn $name<$($t: 'static,)* R: 'static, F: AsyncFn($($t),*) -> R + 'static>(f: F) -> Rc<dyn Fn($($t),*) -> AsyncFnFuture<R>> {
            let f = Rc::new(f);
            Rc::new(move |$($a: $t),*| {
                let f = Rc::clone(&f);
                Box::pin(async move { (&*f)($($a),*).await })
            })
        }
    };
}

shared_async_fn!(ts_shared_async_fn0,);
shared_async_fn!(ts_shared_async_fn1, a: A);
shared_async_fn!(ts_shared_async_fn2, a: A, b: B);
shared_async_fn!(ts_shared_async_fn3, a: A, b: B, c: C);
shared_async_fn!(ts_shared_async_fn4, a: A, b: B, c: C, d: D);
shared_async_fn!(ts_shared_async_fn5, a: A, b: B, c: C, d: D, e: E);
shared_async_fn!(ts_shared_async_fn6, a: A, b: B, c: C, d: D, e: E, g: G);

/// A stored async closure (`Rc<dyn Fn(A) -> AsyncFnFuture<R>>`) passed where an `impl AsyncFn`
/// parameter is expected (`apply(makeStep())`): an async closure that calls it and awaits.
macro_rules! async_fn_ref {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Pass a stored async closure as an `impl AsyncFn` (see the macro's docs).
        pub fn $name<$($t: 'static,)* R: 'static>(f: Rc<dyn Fn($($t),*) -> AsyncFnFuture<R>>) -> impl AsyncFn($($t),*) -> R + 'static {
            async move |$($a: $t),*| f($($a),*).await
        }
    };
}

async_fn_ref!(ts_async_fn_ref0,);
async_fn_ref!(ts_async_fn_ref1, a: A);
async_fn_ref!(ts_async_fn_ref2, a: A, b: B);
async_fn_ref!(ts_async_fn_ref3, a: A, b: B, c: C);
async_fn_ref!(ts_async_fn_ref4, a: A, b: B, c: C, d: D);
async_fn_ref!(ts_async_fn_ref5, a: A, b: B, c: C, d: D, e: E);
async_fn_ref!(ts_async_fn_ref6, a: A, b: B, c: C, d: D, e: E, g: G);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_state_and_shares() {
        let mut n = 0;
        let f = ts_shared_fn0(move || {
            n += 1;
            n
        });
        let g = Rc::clone(&f);
        assert_eq!(f(), 1);
        assert_eq!(g(), 2);
        let add = ts_shared_fn2(|a: i64, b: i64| a + b);
        assert_eq!(add(2, 3), 5);
    }
}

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

/// A `@Sendable` closure stored where Swift stores it is an `Arc<dyn Fn + SwiftSendable>`
/// (docs/design/proposals/multithreaded-concurrency.md §3, stage 2): it does not mutate what it
/// captured, so it needs no `RefCell`, and what it captured is Sendable (`SwiftSendable`, which
/// becomes `Send + Sync` once actors are, stage 4). `ts_send_fn<N>`
/// stores a `@Sendable` function's returned closure or `@escaping @Sendable` parameter.
#[cfg(not(feature = "mt"))]
macro_rules! send_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Store a `Fn + SwiftSendable` closure as a shared `Arc<dyn Fn + SwiftSendable>`.
        pub fn $name<$($t: 'static,)* R: 'static, F: Fn($($t),*) -> R + crate::SwiftSendable + 'static>(f: F) -> std::sync::Arc<dyn Fn($($t),*) -> R + crate::SwiftSendable> {
            std::sync::Arc::new(f)
        }
    };
}

// The threaded runtime (`--threads N`, stage 4): a Sendable closure is `Send + Sync` too.
#[cfg(feature = "mt")]
macro_rules! send_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Store a `Fn + SwiftSendable + Send + Sync` closure as a shared `Arc<dyn …>`.
        pub fn $name<$($t: 'static,)* R: 'static, F: Fn($($t),*) -> R + crate::SwiftSendable + Send + Sync + 'static>(f: F) -> std::sync::Arc<dyn Fn($($t),*) -> R + crate::SwiftSendable + Send + Sync> {
            std::sync::Arc::new(f)
        }
    };
}

send_fn!(ts_send_fn0,);
send_fn!(ts_send_fn1, a: A);
send_fn!(ts_send_fn2, a: A, b: B);
send_fn!(ts_send_fn3, a: A, b: B, c: C);
send_fn!(ts_send_fn4, a: A, b: B, c: C, d: D);
send_fn!(ts_send_fn5, a: A, b: B, c: C, d: D, e: E);
send_fn!(ts_send_fn6, a: A, b: B, c: C, d: D, e: E, g: G);

/// A stored `@Sendable` closure used as a plain one (`let g: (Int) -> Int = sendableF`): Swift
/// converts implicitly; the `Arc<dyn Fn + SwiftSendable>` is wrapped in an `Rc<dyn Fn>` that calls it.
#[cfg(not(feature = "mt"))]
macro_rules! unsend_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Use a stored `@Sendable` closure as a plain stored closure.
        pub fn $name<$($t: 'static,)* R: 'static>(f: std::sync::Arc<dyn Fn($($t),*) -> R + crate::SwiftSendable>) -> Rc<dyn Fn($($t),*) -> R> {
            Rc::new(move |$($a: $t),*| f($($a),*))
        }
    };
}

#[cfg(feature = "mt")]
macro_rules! unsend_fn {
    ($name:ident, $($a:ident : $t:ident),*) => {
        /// Use a stored `@Sendable` closure as a plain stored closure.
        pub fn $name<$($t: 'static,)* R: 'static>(f: std::sync::Arc<dyn Fn($($t),*) -> R + crate::SwiftSendable + Send + Sync>) -> Rc<dyn Fn($($t),*) -> R> {
            Rc::new(move |$($a: $t),*| f($($a),*))
        }
    };
}

unsend_fn!(ts_unsend_fn0,);
unsend_fn!(ts_unsend_fn1, a: A);
unsend_fn!(ts_unsend_fn2, a: A, b: B);
unsend_fn!(ts_unsend_fn3, a: A, b: B, c: C);
unsend_fn!(ts_unsend_fn4, a: A, b: B, c: C, d: D);
unsend_fn!(ts_unsend_fn5, a: A, b: B, c: C, d: D, e: E);
unsend_fn!(ts_unsend_fn6, a: A, b: B, c: C, d: D, e: E, g: G);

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

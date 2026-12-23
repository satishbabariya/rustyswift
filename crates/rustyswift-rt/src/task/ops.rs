//! Swift's `AsyncSequence` operators (`map`, `filter`, `compactMap`, `prefix`, `dropFirst`,
//! `prefix(while:)`, `drop(while:)`) and its async reductions (`reduce`, `first(where:)`,
//! `contains`, `allSatisfy`, `min`, `max`), over any [`AsyncSequence`]: a program's own
//! conformances, `AsyncStream`s and the sequences these operators return.
//!
//! An operator returns an [`AsyncOps`] (or [`AsyncThrowingOps`], when the base sequence's
//! iterator throws): a lazy sequence that makes a fresh iterator over a fresh base iterator each
//! time it is iterated, as Swift's `AsyncMapSequence` & co. do. The closures are synchronous
//! (Swift's may `await`; rustyswift reports an `await` in one at compile time). The two
//! modules [`plain`] and [`throwing`] differ only in what their iterator's `next()` returns:
//! `Option<T>`, or `Result<Option<T>, any Error>` for `for try await`.

use std::cell::RefCell;
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use super::stream::{AsyncIteratorProtocol, AsyncSequence};

type AnyError = Box<dyn Error>;
type NextFut<'a, T> = Pin<Box<dyn Future<Output = Result<Option<T>, AnyError>> + 'a>>;

/// An iterator behind a box: a base sequence's, or an operator's.
#[doc(hidden)]
pub trait DynIter<T> {
    fn next_dyn(&mut self) -> NextFut<'_, T>;
}

impl<I: AsyncIteratorProtocol> DynIter<I::Element> for I {
    fn next_dyn(&mut self) -> NextFut<'_, I::Element> {
        Box::pin(AsyncIteratorProtocol::next(self))
    }
}

type Maker<T> = Rc<dyn Fn() -> Box<dyn DynIter<T>>>;

/// What iterating `s` again starts from: a fresh iterator of `s`.
fn source<S: AsyncSequence + 'static>(s: S) -> Maker<S::Element>
where
    S::AsyncIterator: 'static,
{
    let s = Rc::new(s);
    Rc::new(move || Box::new(s.makeAsyncIterator()) as Box<dyn DynIter<S::Element>>)
}

/// An operator's iterator over its base's, with its own state `st` (made fresh per iteration).
struct OpIter<T, U, St> {
    base: Box<dyn DynIter<T>>,
    st: St,
    step: Rc<dyn Fn(&mut St, T) -> Step<U>>,
}

/// What an operator does with one element of its base.
#[doc(hidden)]
pub enum Step<U> {
    Yield(U),
    Skip,
    End,
}

impl<T: 'static, U: 'static, St: 'static> DynIter<U> for OpIter<T, U, St> {
    fn next_dyn(&mut self) -> NextFut<'_, U> {
        Box::pin(async move {
            loop {
                match self.base.next_dyn().await? {
                    None => return Ok(None),
                    Some(x) => match (self.step)(&mut self.st, x) {
                        Step::Yield(u) => return Ok(Some(u)),
                        Step::Skip => continue,
                        Step::End => return Ok(None),
                    },
                }
            }
        })
    }
}

/// An operator over `s`: each iteration starts a base iterator and the state `init()`.
fn op<S, U, St>(s: S, init: impl Fn() -> St + 'static, step: impl Fn(&mut St, S::Element) -> Step<U> + 'static) -> Maker<U>
where
    S: AsyncSequence + 'static,
    S::AsyncIterator: 'static,
    U: 'static,
    St: 'static,
{
    let base = source(s);
    let step: Rc<dyn Fn(&mut St, S::Element) -> Step<U>> = Rc::new(step);
    Rc::new(move || Box::new(OpIter { base: base(), st: init(), step: step.clone() }) as Box<dyn DynIter<U>>)
}

/// A closure every iteration shares (Swift's operators keep the closure they were given).
fn shared<F>(f: F) -> Rc<RefCell<F>> {
    Rc::new(RefCell::new(f))
}

macro_rules! ops_module {
    ($m:ident, $seq:ident, $iter:ident, $next:ty, |$r:ident| $done:expr, $out:ty, |$v:ident| $wrap:expr) => {
        /// The operators and reductions over a sequence whose iterator does (`throwing`) or does
        /// not (`plain`) throw.
        pub mod $m {
            use super::*;

            /// What a reduction returns: its value (or the base's error).
            pub type Out<R> = $out;

            fn out<R>($v: Result<R, AnyError>) -> Out<R> {
                $wrap
            }

            /// The sequence an operator returns.
            pub struct $seq<T> {
                make: Maker<T>,
            }

            impl<T> Clone for $seq<T> {
                fn clone(&self) -> Self {
                    $seq { make: self.make.clone() }
                }
            }

            impl<T> $seq<T> {
                /// `seq.makeAsyncIterator()` (what `for await` calls)
                #[allow(non_snake_case)]
                pub fn makeAsyncIterator(&self) -> $iter<T> {
                    $iter { it: Rc::new(RefCell::new((self.make)())) }
                }
            }

            /// Its iterator. A copy shares its position (as a stream's iterator does).
            pub struct $iter<T> {
                it: Rc<RefCell<Box<dyn DynIter<T>>>>,
            }

            impl<T> Clone for $iter<T> {
                fn clone(&self) -> Self {
                    $iter { it: self.it.clone() }
                }
            }

            impl<T> $iter<T> {
                /// `await it.next()` / `try await it.next()`
                #[allow(clippy::await_holding_refcell_ref)]
                pub async fn next(&mut self) -> $next {
                    let $r = self.it.borrow_mut().next_dyn().await;
                    $done
                }
            }

            impl<T: Clone + 'static> AsyncSequence for $seq<T> {
                type Element = T;
                type AsyncIterator = $iter<T>;
                fn makeAsyncIterator(&self) -> $iter<T> {
                    $seq::makeAsyncIterator(self)
                }
            }

            impl<T: Clone> AsyncIteratorProtocol for $iter<T> {
                type Element = T;
                fn next(&mut self) -> impl Future<Output = Result<Option<T>, AnyError>> {
                    let it = self.it.clone();
                    #[allow(clippy::await_holding_refcell_ref)]
                    async move { it.borrow_mut().next_dyn().await }
                }
            }

            fn wrap<T>(make: Maker<T>) -> $seq<T> {
                $seq { make }
            }

            /// `s.map { … }`
            pub fn map<S, U: 'static>(s: S, f: impl FnMut(S::Element) -> U + 'static) -> $seq<U>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                let f = shared(f);
                wrap(op(s, || (), move |_, x| Step::Yield((&mut *f.borrow_mut())(x))))
            }

            /// `s.filter { … }`
            pub fn filter<S>(s: S, f: impl FnMut(S::Element) -> bool + 'static) -> $seq<S::Element>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                let f = shared(f);
                wrap(op(s, || (), move |_, x: S::Element| if (&mut *f.borrow_mut())(x.clone()) { Step::Yield(x) } else { Step::Skip }))
            }

            /// `s.compactMap { … }`
            pub fn compactMap<S, U: 'static>(s: S, f: impl FnMut(S::Element) -> Option<U> + 'static) -> $seq<U>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                let f = shared(f);
                wrap(op(s, || (), move |_, x| match (&mut *f.borrow_mut())(x) {
                    Some(u) => Step::Yield(u),
                    None => Step::Skip,
                }))
            }

            /// `s.prefix(n)`
            pub fn prefix<S>(s: S, n: i64) -> $seq<S::Element>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                assert!(n >= 0, "Can't prefix a negative number of elements from an async sequence");
                wrap(op(s, || 0i64, move |taken, x| {
                    if *taken >= n {
                        return Step::End;
                    }
                    *taken += 1;
                    Step::Yield(x)
                }))
            }

            /// `s.dropFirst(n)`
            pub fn dropFirst<S>(s: S, n: i64) -> $seq<S::Element>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                assert!(n >= 0, "Can't drop a negative number of elements from an async sequence");
                wrap(op(s, || 0i64, move |dropped, x| {
                    if *dropped < n {
                        *dropped += 1;
                        return Step::Skip;
                    }
                    Step::Yield(x)
                }))
            }

            /// `s.prefix(while: …)`
            pub fn prefix_while<S>(s: S, f: impl FnMut(S::Element) -> bool + 'static) -> $seq<S::Element>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                let f = shared(f);
                wrap(op(s, || false, move |done, x: S::Element| {
                    if *done || !(&mut *f.borrow_mut())(x.clone()) {
                        *done = true;
                        return Step::End;
                    }
                    Step::Yield(x)
                }))
            }

            /// `s.drop(while: …)`
            pub fn drop_while<S>(s: S, f: impl FnMut(S::Element) -> bool + 'static) -> $seq<S::Element>
            where
                S: AsyncSequence + 'static,
                S::AsyncIterator: 'static,
            {
                let f = shared(f);
                wrap(op(s, || true, move |dropping, x: S::Element| {
                    if *dropping && (&mut *f.borrow_mut())(x.clone()) {
                        return Step::Skip;
                    }
                    *dropping = false;
                    Step::Yield(x)
                }))
            }

            /// Every element of `s`, in order, to `each` until it returns `false`.
            async fn each<S: AsyncSequence>(s: &S, mut each: impl FnMut(S::Element) -> bool) -> Result<(), AnyError> {
                let mut it = s.makeAsyncIterator();
                while let Some(x) = AsyncIteratorProtocol::next(&mut it).await? {
                    if !each(x) {
                        break;
                    }
                }
                Ok(())
            }

            /// `await s.reduce(initial) { … }`
            pub async fn reduce<S: AsyncSequence, R>(s: S, initial: R, mut f: impl FnMut(R, S::Element) -> R) -> Out<R> {
                let mut acc = Some(initial);
                let r = each(&s, |x| {
                    acc = Some(f(acc.take().unwrap(), x));
                    true
                })
                .await
                .map(|()| acc.take().unwrap());
                out(r)
            }

            /// `await s.reduce(into: initial) { … }`
            pub async fn reduce_into<S: AsyncSequence, R>(s: S, initial: R, mut f: impl FnMut(&mut R, S::Element)) -> Out<R> {
                let mut acc = initial;
                let r = each(&s, |x| {
                    f(&mut acc, x);
                    true
                })
                .await
                .map(|()| acc);
                out(r)
            }

            /// `await s.first(where: …)`
            pub async fn first_where<S: AsyncSequence>(s: S, mut f: impl FnMut(S::Element) -> bool) -> Out<Option<S::Element>> {
                let mut found = None;
                let r = each(&s, |x| {
                    if f(x.clone()) {
                        found = Some(x);
                        return false;
                    }
                    true
                })
                .await
                .map(|()| found);
                out(r)
            }

            /// `await s.contains(where: …)`
            pub async fn contains_where<S: AsyncSequence>(s: S, mut f: impl FnMut(S::Element) -> bool) -> Out<bool> {
                let mut found = false;
                let r = each(&s, |x| {
                    found = f(x);
                    !found
                })
                .await
                .map(|()| found);
                out(r)
            }

            /// `await s.allSatisfy { … }`
            pub async fn all_satisfy<S: AsyncSequence>(s: S, mut f: impl FnMut(S::Element) -> bool) -> Out<bool> {
                let mut all = true;
                let r = each(&s, |x| {
                    all = f(x);
                    all
                })
                .await
                .map(|()| all);
                out(r)
            }

            /// `await s.contains(x)`
            pub async fn contains<S: AsyncSequence>(s: S, v: S::Element) -> Out<bool>
            where
                S::Element: PartialEq,
            {
                contains_where(s, |x| x == v).await
            }

            /// `await s.min()` / `await s.max()` (by `by`: `true` when the new element replaces
            /// the one kept)
            pub async fn extreme<S: AsyncSequence>(s: S, mut by: impl FnMut(&S::Element, &S::Element) -> bool) -> Out<Option<S::Element>> {
                let mut best: Option<S::Element> = None;
                let r = each(&s, |x| {
                    if best.as_ref().is_none_or(|b| by(&x, b)) {
                        best = Some(x);
                    }
                    true
                })
                .await
                .map(|()| best);
                out(r)
            }
        }
    };
}

ops_module!(plain, AsyncOps, AsyncOpsIterator, Option<T>, |r| r.unwrap_or(None), R, |v| v.unwrap_or_else(|_| unreachable!("a non-throwing async sequence threw")));
ops_module!(throwing, AsyncThrowingOps, AsyncThrowingOpsIterator, Result<Option<T>, AnyError>, |r| r, Result<R, AnyError>, |v| v);

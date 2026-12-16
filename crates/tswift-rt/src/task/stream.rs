//! `AsyncStream`, `AsyncThrowingStream` and checked continuations (`docs/DESIGN.md`,
//! "Concurrency" §1.6). Each is a future that stores the waiting task's waker and returns
//! `Pending` until a producer (another task, or the same one earlier) supplies a value, so they
//! need nothing from the executor beyond wakers.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::error::Error;
use std::future::Future;
use std::rc::Rc;
use std::task::{Poll, Waker};

type AnyError = Box<dyn Error>;

struct StreamState<T> {
    buf: VecDeque<T>,
    finished: bool,
    error: Option<AnyError>,
    waiter: Option<Waker>,
    /// live `Continuation` copies: when the last one goes, the stream finishes
    senders: usize,
    /// an iterator was made (a stream has one consumer)
    iterated: bool,
}

impl<T> StreamState<T> {
    fn finish(&mut self, error: Option<AnyError>) {
        if !self.finished {
            self.finished = true;
            self.error = error;
        }
        if let Some(w) = self.waiter.take() {
            w.wake();
        }
    }
}

type Shared<T> = Rc<RefCell<StreamState<T>>>;

fn new_state<T>() -> Shared<T> {
    Rc::new(RefCell::new(StreamState { buf: VecDeque::new(), finished: false, error: None, waiter: None, senders: 0, iterated: false }))
}

fn continuation<T>(state: &Shared<T>) -> Continuation<T> {
    state.borrow_mut().senders += 1;
    Continuation { state: state.clone() }
}

/// The producer side of a stream (`AsyncStream<T>.Continuation`). Copies share the stream;
/// dropping the last one finishes it, as releasing the continuation does in Swift.
pub struct Continuation<T> {
    state: Shared<T>,
}

impl<T> Clone for Continuation<T> {
    fn clone(&self) -> Self {
        continuation(&self.state)
    }
}

impl<T> Drop for Continuation<T> {
    fn drop(&mut self) {
        let mut s = self.state.borrow_mut();
        s.senders -= 1;
        if s.senders == 0 {
            s.finish(None);
        }
    }
}

impl<T> Continuation<T> {
    /// `continuation.yield(v)`: buffered for the consumer; dropped once the stream finished.
    pub fn r#yield(&self, value: T) {
        let mut s = self.state.borrow_mut();
        if s.finished {
            return;
        }
        s.buf.push_back(value);
        if let Some(w) = s.waiter.take() {
            w.wake();
        }
    }

    /// `continuation.finish()`
    pub fn finish(&self) {
        self.state.borrow_mut().finish(None);
    }

    /// `continuation.finish(throwing: e)` (an `AsyncThrowingStream`)
    pub fn finish_throwing(&self, error: AnyError) {
        self.state.borrow_mut().finish(Some(error));
    }
}

fn start_iterating<T>(state: &Shared<T>) {
    let mut s = state.borrow_mut();
    if s.iterated {
        panic!("Fatal error: attempt to await next() on more than one task");
    }
    s.iterated = true;
}

/// The next element; `Err` once for a stream that finished with an error. Cancellation of the
/// consuming task ends the iteration, as in Swift.
fn next<T>(state: &Shared<T>) -> impl Future<Output = Result<Option<T>, AnyError>> + use<T> {
    let state = state.clone();
    std::future::poll_fn(move |cx| {
        let mut s = state.borrow_mut();
        if let Some(v) = s.buf.pop_front() {
            return Poll::Ready(Ok(Some(v)));
        }
        if s.finished {
            return Poll::Ready(match s.error.take() {
                Some(e) => Err(e),
                None => Ok(None),
            });
        }
        if super::is_cancelled() {
            s.finish(None);
            return Poll::Ready(Ok(None));
        }
        s.waiter = Some(cx.waker().clone());
        Poll::Pending
    })
}

macro_rules! stream_type {
    ($stream:ident, $iter:ident) => {
        pub struct $stream<T> {
            state: Shared<T>,
        }

        impl<T> $stream<T> {
            /// `Stream<T> { continuation in … }`: runs `build` at once (a one-expression body's
            /// value, such as a `Task`, is dropped).
            pub fn new<R>(build: impl FnOnce(Continuation<T>) -> R) -> Self {
                let state = new_state();
                let _ = build(continuation(&state));
                $stream { state }
            }

            /// `Stream.makeStream(of: T.self)`: the stream and its continuation.
            pub fn makeStream() -> (Self, Continuation<T>) {
                let state = new_state();
                let c = continuation(&state);
                ($stream { state }, c)
            }

            /// `stream.makeAsyncIterator()` (what `for await` calls)
            pub fn makeAsyncIterator(self) -> $iter<T> {
                start_iterating(&self.state);
                $iter { state: self.state }
            }
        }

        pub struct $iter<T> {
            state: Shared<T>,
        }

        // a copy shares the buffer, like Swift's `AsyncStream` (a struct over shared storage);
        // generic code needs `Clone` (Swift generic parameters are copyable)
        impl<T> Clone for $stream<T> {
            fn clone(&self) -> Self {
                $stream { state: self.state.clone() }
            }
        }

        impl<T> Clone for $iter<T> {
            fn clone(&self) -> Self {
                $iter { state: self.state.clone() }
            }
        }
    };
}

stream_type!(AsyncStream, AsyncStreamIterator);
stream_type!(AsyncThrowingStream, AsyncThrowingStreamIterator);

impl<T> AsyncStreamIterator<T> {
    /// `await it.next()`
    pub fn next(&mut self) -> impl Future<Output = Option<T>> + use<T> {
        let f = next(&self.state);
        async move { f.await.unwrap_or(None) }
    }
}

impl<T> AsyncThrowingStreamIterator<T> {
    /// `try await it.next()`
    pub fn next(&mut self) -> impl Future<Output = Result<Option<T>, AnyError>> + use<T> {
        next(&self.state)
    }
}

/// Swift `AsyncIteratorProtocol`, for a generic constraint `I: AsyncIteratorProtocol`. A
/// conformance forwards to the type's own `next()` (generated by the compiler for user types);
/// `next` always reports errors, as a generic `AsyncSequence`'s iterator may throw (Swift 5's
/// `for try await` over a generic sequence).
///
/// The trait is not in the prelude: a conforming type's own `next()` is what concrete code
/// calls, and the forwarding impl calls it with method syntax without reaching this trait.
pub trait AsyncIteratorProtocol {
    /// `Clone`: Swift elements are copyable, and generic code copies them (`copy x`)
    type Element: Clone;
    #[allow(non_snake_case)]
    fn next(&mut self) -> impl Future<Output = Result<Option<Self::Element>, AnyError>>;
}

/// Swift `AsyncSequence`, for a generic constraint `S: AsyncSequence` (`S.Element`,
/// `S.AsyncIterator`, `s.makeAsyncIterator()`). `makeAsyncIterator` borrows, as a type's own
/// (non-`consuming`) method does, so iterating a generic sequence does not consume it.
pub trait AsyncSequence {
    type Element: Clone;
    type AsyncIterator: AsyncIteratorProtocol<Element = Self::Element>;
    #[allow(non_snake_case)]
    fn makeAsyncIterator(&self) -> Self::AsyncIterator;
}

/// A class (`Rc<C>`) is a sequence when its object is.
impl<S: AsyncSequence + ?Sized> AsyncSequence for Rc<S> {
    type Element = S::Element;
    type AsyncIterator = S::AsyncIterator;
    fn makeAsyncIterator(&self) -> S::AsyncIterator {
        (**self).makeAsyncIterator()
    }
}

macro_rules! stream_conformance {
    ($stream:ident, $iter:ident, $ok:expr) => {
        impl<T: Clone> AsyncSequence for $stream<T> {
            type Element = T;
            type AsyncIterator = $iter<T>;
            fn makeAsyncIterator(&self) -> $iter<T> {
                $stream::makeAsyncIterator(self.clone())
            }
        }

        impl<T: Clone> AsyncIteratorProtocol for $iter<T> {
            type Element = T;
            fn next(&mut self) -> impl Future<Output = Result<Option<T>, AnyError>> {
                let f = $iter::next(self);
                async move { $ok(f.await) }
            }
        }
    };
}

stream_conformance!(AsyncStream, AsyncStreamIterator, Ok);
stream_conformance!(AsyncThrowingStream, AsyncThrowingStreamIterator, std::convert::identity);

struct Slot<T> {
    value: Option<T>,
    resumed: bool,
    waiter: Option<Waker>,
}

/// `CheckedContinuation<T, E>` (also `UnsafeContinuation`): resumes its waiting task once.
pub struct CheckedContinuation<T> {
    slot: Rc<RefCell<Slot<T>>>,
}

impl<T> Clone for CheckedContinuation<T> {
    fn clone(&self) -> Self {
        CheckedContinuation { slot: self.slot.clone() }
    }
}

impl<T> CheckedContinuation<T> {
    #[track_caller]
    fn fill(&self, v: T) {
        let mut s = self.slot.borrow_mut();
        if s.resumed {
            panic!("SWIFT TASK CONTINUATION MISUSE: tried to resume its continuation more than once");
        }
        s.resumed = true;
        s.value = Some(v);
        if let Some(w) = s.waiter.take() {
            w.wake();
        }
    }
}

impl<T> CheckedContinuation<T> {
    /// `continuation.resume(returning: v)` (`resume()` passes `()`)
    #[track_caller]
    pub fn resume_returning(&self, v: T) {
        self.fill(v)
    }
}

impl<T> CheckedContinuation<Result<T, AnyError>> {
    /// `continuation.resume(returning: v)` on a throwing continuation
    #[track_caller]
    pub fn resume_ok(&self, v: T) {
        self.fill(Ok(v))
    }

    /// `continuation.resume(throwing: e)`
    #[track_caller]
    pub fn resume_throwing(&self, e: AnyError) {
        self.fill(Err(e))
    }
}

fn with_slot<T: 'static, R>(body: impl FnOnce(CheckedContinuation<T>) -> R) -> impl Future<Output = T> {
    let slot = Rc::new(RefCell::new(Slot { value: None, resumed: false, waiter: None }));
    let _ = body(CheckedContinuation { slot: slot.clone() });
    std::future::poll_fn(move |cx| {
        let mut s = slot.borrow_mut();
        match s.value.take() {
            Some(v) => Poll::Ready(v),
            None => {
                s.waiter = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })
}

/// `await withCheckedContinuation { c in … }`: runs the body at once, then waits for the resume.
pub fn with_checked_continuation<T: 'static, R>(body: impl FnOnce(CheckedContinuation<T>) -> R) -> impl Future<Output = T> {
    with_slot(body)
}

/// `try await withCheckedThrowingContinuation { c in … }`
pub fn with_checked_throwing_continuation<T: 'static, R>(body: impl FnOnce(CheckedContinuation<Result<T, AnyError>>) -> R) -> impl Future<Output = Result<T, AnyError>> {
    with_slot(body)
}

#[cfg(test)]
mod tests {
    use super::super::{block_on, spawn, yield_now};
    use super::*;

    #[test]
    fn stream_yields_in_order_and_ends_when_finished() {
        let out = block_on(async {
            let s = AsyncStream::new(|c| {
                spawn(
                    async move {
                        for i in 0..3 {
                            c.r#yield(i);
                            yield_now().await;
                        }
                        c.finish();
                    },
                    None,
                );
            });
            let mut it = s.makeAsyncIterator();
            let mut got = vec![];
            while let Some(x) = it.next().await {
                got.push(x);
            }
            got
        });
        assert_eq!(out, vec![0, 1, 2]);
    }

    #[test]
    fn dropping_the_last_continuation_finishes() {
        let out = block_on(async {
            let (s, c) = AsyncStream::<i64>::makeStream();
            c.r#yield(7);
            drop(c);
            let mut it = s.makeAsyncIterator();
            (it.next().await, it.next().await)
        });
        assert_eq!(out, (Some(7), None));
    }

    #[test]
    fn throwing_stream_reports_its_error_once() {
        let out = block_on(async {
            let s = AsyncThrowingStream::<i64>::new(|c| {
                c.r#yield(1);
                c.finish_throwing("bad".into());
            });
            let mut it = s.makeAsyncIterator();
            let a = it.next().await.unwrap();
            let b = it.next().await.map_err(|e| e.to_string());
            let c = it.next().await.unwrap();
            (a, b, c)
        });
        assert_eq!(out, (Some(1), Err("bad".to_string()), None));
    }

    #[test]
    fn continuation_resumed_from_another_task() {
        let v = block_on(async {
            with_checked_continuation(|c: CheckedContinuation<i64>| {
                spawn(
                    async move {
                        yield_now().await;
                        c.resume_returning(42);
                    },
                    None,
                );
            })
            .await
        });
        assert_eq!(v, 42);
    }

    #[test]
    #[should_panic(expected = "more than once")]
    fn double_resume_traps() {
        block_on(async {
            with_checked_continuation(|c: CheckedContinuation<i64>| {
                c.resume_returning(1);
                c.resume_returning(2);
            })
            .await
        });
    }
}

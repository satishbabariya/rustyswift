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

use crate::describe::{Mirror, SwiftDescription, TypeName};
use crate::errors::SwiftError;

type AnyError = Box<dyn Error>;

// Everything here is generic or `#[inline]`: code the runtime does not itself call is compiled
// into the programs that use it, so programs without streams keep their machine code.

/// `AsyncStream<T>.Continuation.BufferingPolicy` (also the throwing stream's): how many
/// elements the stream keeps while no one is waiting for one.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub enum BufferingPolicy {
    /// `.unbounded`: every element (the default)
    unbounded,
    /// `.bufferingOldest(n)`: the first `n`; a newer element is dropped
    bufferingOldest(i64),
    /// `.bufferingNewest(n)`: the last `n`; the oldest is dropped to make room
    bufferingNewest(i64),
}

/// `Continuation.YieldResult`, what `yield` returns: `.enqueued(remaining:)` (room left in the
/// buffer; `Int.max` when unbounded), `.dropped(element)` (the element the policy dropped: this
/// one, or with `.bufferingNewest` the oldest buffered one), `.terminated` (the stream ended).
#[allow(non_camel_case_types)]
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub enum YieldResult<T> {
    enqueued(i64),
    dropped(T),
    terminated,
}

impl<T: SwiftDescription> SwiftDescription for YieldResult<T> {
    #[inline]
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_enum::<Self>();
        match self {
            YieldResult::enqueued(n) => {
                m.case("enqueued");
                m.field("remaining", n);
            }
            YieldResult::dropped(v) => {
                m.case("dropped");
                m.field("", v);
            }
            YieldResult::terminated => m.case("terminated"),
        }
    }
    #[inline]
    fn ts_type_name(n: &mut TypeName) {
        n.std("AsyncStream<_>.Continuation.YieldResult")
    }
}

/// `AsyncStream<T>.Continuation.Termination`, what `onTermination` is called with.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Termination {
    /// `finish()` was called (or the last continuation went away)
    finished,
    /// the consumer went away: its task was cancelled, or the stream and its iterator were dropped
    cancelled,
}

impl SwiftDescription for Termination {
    #[inline]
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_enum::<Self>();
        m.case(match self {
            Termination::finished => "finished",
            Termination::cancelled => "cancelled",
        });
    }
    #[inline]
    fn ts_type_name(n: &mut TypeName) {
        n.std("AsyncStream<_>.Continuation.Termination")
    }
}

/// `AsyncThrowingStream<T, Error>.Continuation.Termination`: `.finished(error)` carries the
/// error `finish(throwing:)` was given (`nil` for `finish()`).
#[allow(non_camel_case_types)]
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ThrowingTermination {
    finished(Option<SwiftError>),
    cancelled,
}

impl SwiftDescription for ThrowingTermination {
    #[inline]
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_enum::<Self>();
        match self {
            ThrowingTermination::finished(e) => {
                m.case("finished");
                m.field("", e);
            }
            ThrowingTermination::cancelled => m.case("cancelled"),
        }
    }
    #[inline]
    fn ts_type_name(n: &mut TypeName) {
        n.std("AsyncThrowingStream<_, Error>.Continuation.Termination")
    }
}

/// How a stream ended, for its `onTermination` handler.
enum Ended {
    Finished(Option<SwiftError>),
    Cancelled,
}

type Handler = Box<dyn FnOnce(Ended)>;

struct StreamState<T> {
    buf: VecDeque<T>,
    /// an element handed to the consumer that was waiting for one when it was yielded (it does
    /// not take room in the buffer, as in Swift)
    handed: Option<T>,
    policy: BufferingPolicy,
    finished: bool,
    error: Option<AnyError>,
    waiter: Option<Waker>,
    /// live `Continuation` copies: when the last one goes, the stream finishes
    senders: usize,
    /// live copies of the stream and its iterator: when the last one goes, the stream is cancelled
    consumers: usize,
    /// an iterator was made (a stream has one consumer)
    iterated: bool,
    on_termination: Option<Handler>,
}

impl<T> StreamState<T> {
    /// Ends the stream; returns the `onTermination` handler to call (after the borrow ends:
    /// it may use the continuation).
    #[inline]
    fn finish(&mut self, error: Option<AnyError>) -> Option<Handler> {
        if !self.finished {
            self.finished = true;
            self.error = error;
        }
        if let Some(w) = self.waiter.take() {
            w.wake();
        }
        self.on_termination.take()
    }

    /// The consumer went away (or its task was cancelled): the stream ends. What it buffered
    /// is still delivered to a consumer that asks.
    #[inline]
    fn cancel(&mut self) -> Option<Handler> {
        let h = self.on_termination.take();
        self.finish(None);
        h
    }

    /// `yield(v)` under the buffering policy (Swift's `_Storage.yield`).
    #[inline]
    fn push(&mut self, value: T) -> YieldResult<T> {
        if self.finished {
            return YieldResult::terminated;
        }
        // a waiting consumer takes the element at once
        if self.buf.is_empty() && self.handed.is_none() && self.waiter.is_some() {
            self.handed = Some(value);
            self.waiter.take().expect("waiter").wake();
            return YieldResult::enqueued(match self.policy {
                BufferingPolicy::unbounded => i64::MAX,
                BufferingPolicy::bufferingOldest(n) | BufferingPolicy::bufferingNewest(n) => n,
            });
        }
        let count = self.buf.len() as i64;
        match self.policy {
            BufferingPolicy::unbounded => {
                self.buf.push_back(value);
                YieldResult::enqueued(i64::MAX)
            }
            BufferingPolicy::bufferingOldest(n) => {
                if count < n {
                    self.buf.push_back(value);
                    YieldResult::enqueued(n - (count + 1))
                } else {
                    YieldResult::dropped(value)
                }
            }
            BufferingPolicy::bufferingNewest(n) => {
                if count < n {
                    self.buf.push_back(value);
                    YieldResult::enqueued(n - (count + 1))
                } else if count > 0 {
                    let old = self.buf.pop_front().expect("element");
                    self.buf.push_back(value);
                    YieldResult::dropped(old)
                } else {
                    YieldResult::dropped(value)
                }
            }
        }
    }
}

#[inline]
fn run_handler(h: Option<Handler>, how: Ended) {
    if let Some(h) = h {
        h(how);
    }
}

type Shared<T> = Rc<RefCell<StreamState<T>>>;

#[inline]
fn new_state<T>(policy: BufferingPolicy) -> Shared<T> {
    // a negative limit is Swift's precondition failure
    if let BufferingPolicy::bufferingOldest(n) | BufferingPolicy::bufferingNewest(n) = policy
        && n < 0
    {
        panic!("Fatal error: a stream's buffering limit cannot be negative");
    }
    Rc::new(RefCell::new(StreamState {
        buf: VecDeque::new(),
        handed: None,
        policy,
        finished: false,
        error: None,
        waiter: None,
        senders: 0,
        consumers: 0,
        iterated: false,
        on_termination: None,
    }))
}

#[inline]
fn continuation<T>(state: &Shared<T>) -> Continuation<T> {
    state.borrow_mut().senders += 1;
    Continuation { state: state.clone() }
}

#[inline]
fn consumer<T>(state: &Shared<T>) -> Shared<T> {
    state.borrow_mut().consumers += 1;
    state.clone()
}

#[inline]
fn drop_consumer<T>(state: &Shared<T>) {
    let h = {
        let mut s = state.borrow_mut();
        s.consumers -= 1;
        if s.consumers == 0 && !s.finished { s.cancel() } else { None }
    };
    run_handler(h, Ended::Cancelled);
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
        let h = {
            let mut s = self.state.borrow_mut();
            s.senders -= 1;
            if s.senders == 0 { s.finish(None) } else { None }
        };
        run_handler(h, Ended::Finished(None));
    }
}

impl<T> Continuation<T> {
    /// `continuation.yield(v)`: buffered for the consumer under the stream's buffering policy.
    pub fn r#yield(&self, value: T) -> YieldResult<T> {
        self.state.borrow_mut().push(value)
    }

    /// `continuation.finish()`: the consumer still gets what is buffered, then `nil`.
    pub fn finish(&self) {
        let h = self.state.borrow_mut().finish(None);
        run_handler(h, Ended::Finished(None));
    }

    /// `continuation.finish(throwing: e)` (an `AsyncThrowingStream`)
    pub fn finish_throwing(&self, error: AnyError) {
        let e = SwiftError::from_box(error);
        let h = self.state.borrow_mut().finish(Some(Box::new(e.clone())));
        run_handler(h, Ended::Finished(Some(e)));
    }

    /// `continuation.onTermination = { termination in … }` on an `AsyncStream`: called once,
    /// when the stream finishes or its consumer goes away; at once if it already ended.
    pub fn set_on_termination(&self, f: impl FnOnce(Termination) + 'static) {
        self.on_termination(Box::new(move |how| {
            f(match how {
                Ended::Finished(_) => Termination::finished,
                Ended::Cancelled => Termination::cancelled,
            })
        }));
    }

    /// `continuation.onTermination = { … }` on an `AsyncThrowingStream`
    pub fn set_on_termination_throwing(&self, f: impl FnOnce(ThrowingTermination) + 'static) {
        self.on_termination(Box::new(move |how| {
            f(match how {
                Ended::Finished(e) => ThrowingTermination::finished(e),
                Ended::Cancelled => ThrowingTermination::cancelled,
            })
        }));
    }

    #[inline]
    fn on_termination(&self, h: Handler) {
        let mut s = self.state.borrow_mut();
        if s.finished {
            // Swift: a handler set after the stream ended is not called
            return;
        }
        s.on_termination = Some(h);
    }

    /// `continuation.onTermination = nil`
    pub fn clear_on_termination(&self) {
        self.state.borrow_mut().on_termination = None;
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
        // a cancelled consumer ends the stream (`onTermination` gets `.cancelled`) and then
        // takes what is buffered, as Swift's cancellation handler does
        if super::is_cancelled() {
            let h = {
                let mut s = state.borrow_mut();
                if s.finished { None } else { s.cancel() }
            };
            run_handler(h, Ended::Cancelled);
        }
        let mut s = state.borrow_mut();
        if let Some(v) = s.handed.take().or_else(|| s.buf.pop_front()) {
            return Poll::Ready(Ok(Some(v)));
        }
        if s.finished {
            return Poll::Ready(match s.error.take() {
                Some(e) => Err(e),
                None => Ok(None),
            });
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
                Self::with_policy(BufferingPolicy::unbounded, build)
            }

            /// `Stream<T>(bufferingPolicy: p) { continuation in … }`
            pub fn with_policy<R>(policy: BufferingPolicy, build: impl FnOnce(Continuation<T>) -> R) -> Self {
                let state = new_state(policy);
                let s = $stream { state: consumer(&state) };
                let _ = build(continuation(&state));
                s
            }

            /// `Stream.makeStream(of: T.self)`: the stream and its continuation.
            pub fn makeStream() -> (Self, Continuation<T>) {
                Self::make_stream_with_policy(BufferingPolicy::unbounded)
            }

            /// `Stream.makeStream(of: T.self, bufferingPolicy: p)`
            pub fn make_stream_with_policy(policy: BufferingPolicy) -> (Self, Continuation<T>) {
                let state = new_state(policy);
                let c = continuation(&state);
                ($stream { state: consumer(&state) }, c)
            }

            /// `stream.makeAsyncIterator()` (what `for await` calls)
            pub fn makeAsyncIterator(self) -> $iter<T> {
                start_iterating(&self.state);
                $iter { state: consumer(&self.state) }
            }
        }

        pub struct $iter<T> {
            state: Shared<T>,
        }

        // a copy shares the buffer, like Swift's `AsyncStream` (a struct over shared storage);
        // generic code needs `Clone` (Swift generic parameters are copyable)
        impl<T> Clone for $stream<T> {
            fn clone(&self) -> Self {
                $stream { state: consumer(&self.state) }
            }
        }

        impl<T> Clone for $iter<T> {
            fn clone(&self) -> Self {
                $iter { state: consumer(&self.state) }
            }
        }

        // when the stream and its iterator are gone, the stream is cancelled: `yield` returns
        // `.terminated` and `onTermination` gets `.cancelled`
        impl<T> Drop for $stream<T> {
            fn drop(&mut self) {
                drop_consumer(&self.state);
            }
        }

        impl<T> Drop for $iter<T> {
            fn drop(&mut self) {
                drop_consumer(&self.state);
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
    fn buffering_policies_and_yield_results() {
        let (_s, c) = AsyncStream::<i64>::make_stream_with_policy(BufferingPolicy::bufferingOldest(2));
        assert_eq!((c.r#yield(1), c.r#yield(2), c.r#yield(3)), (YieldResult::enqueued(1), YieldResult::enqueued(0), YieldResult::dropped(3)));
        let (s, c) = AsyncStream::<i64>::make_stream_with_policy(BufferingPolicy::bufferingNewest(2));
        assert_eq!((c.r#yield(1), c.r#yield(2), c.r#yield(3)), (YieldResult::enqueued(1), YieldResult::enqueued(0), YieldResult::dropped(1)));
        c.finish();
        assert_eq!(c.r#yield(4), YieldResult::terminated);
        let got = block_on(async {
            let mut it = s.makeAsyncIterator();
            (it.next().await, it.next().await, it.next().await)
        });
        assert_eq!(got, (Some(2), Some(3), None));
        let (_s, c) = AsyncStream::<i64>::make_stream_with_policy(BufferingPolicy::bufferingNewest(0));
        assert_eq!(c.r#yield(1), YieldResult::dropped(1));
        let (_s, c) = AsyncStream::<i64>::makeStream();
        assert_eq!(c.r#yield(1), YieldResult::enqueued(i64::MAX));
    }

    #[test]
    fn a_waiting_consumer_takes_the_element_without_buffering_it() {
        let got = block_on(async {
            let (s, c) = AsyncStream::<i64>::make_stream_with_policy(BufferingPolicy::bufferingOldest(1));
            let consumer = crate::task::Task::spawn(async move {
                let mut it = s.makeAsyncIterator();
                let mut v = vec![];
                while let Some(x) = it.next().await {
                    v.push(x);
                }
                v
            });
            yield_now().await;
            let r = (c.r#yield(1), c.r#yield(2), c.r#yield(3));
            c.finish();
            (r, consumer.value().await)
        });
        assert_eq!(got, ((YieldResult::enqueued(1), YieldResult::enqueued(0), YieldResult::dropped(3)), vec![1, 2]));
    }

    #[test]
    fn on_termination() {
        let log = Rc::new(RefCell::new(vec![]));
        let (s, c) = AsyncStream::<i64>::makeStream();
        let l = log.clone();
        c.set_on_termination(move |t| l.borrow_mut().push(t));
        c.finish();
        c.finish();
        drop(s);
        // the consumer going away cancels a stream that has not finished
        let (s, c) = AsyncStream::<i64>::makeStream();
        let l = log.clone();
        c.set_on_termination(move |t| l.borrow_mut().push(t));
        let it = s.makeAsyncIterator();
        drop(it);
        assert_eq!(c.r#yield(1), YieldResult::terminated);
        assert_eq!(*log.borrow(), vec![Termination::finished, Termination::cancelled]);
        // a throwing stream's handler gets the error
        let (_s, c) = AsyncThrowingStream::<i64>::makeStream();
        let got = Rc::new(RefCell::new(String::new()));
        let g = got.clone();
        c.set_on_termination_throwing(move |t| *g.borrow_mut() = t.description());
        c.finish_throwing("bad".into());
        assert_eq!(*got.borrow(), "finished(Optional(bad))");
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

//! Actors on the threaded executor (docs/design/proposals/multithreaded-concurrency.md §5.2,
//! §5.3, stage 4): each actor, and each global actor other than `MainActor`, is a serial
//! executor, an [`ActorQueue`].
//!
//! **One job at a time, reentrant at suspension points.** A task runs actor-isolated code while
//! it holds the actor's turn. It takes the turn when it is polled and gives it back whenever it
//! suspends, so between two suspension points an actor runs one job, and at an `await` the actor
//! is free for other tasks: `balance += await f()` behaves as in Swift.
//!
//! - [`isolated`] wraps the body of an actor's `async` method (and of a function isolated to a
//!   global actor, and of a `Task { }` that inherits an actor's isolation): it takes the turn for
//!   each poll of the body and gives it back when the poll returns.
//! - [`enter`] is a synchronous access from outside, under `await`: a call of a synchronous
//!   method, a property read. Its guard holds the turn until the access ends; nothing awaits
//!   while it lives.
//!
//! **Reentrancy within a task.** The turn belongs to a task, not to a poll: a task that holds an
//! actor's turn (an `async` method that calls another method of the same actor, or `await
//! other.m()` where `other` is `self`) passes through. Another task waits: its waker is kept and
//! woken when the turn is given back. No lock is held while a task is suspended, so two actors
//! cannot deadlock each other.
//!
//! With one worker no two polls overlap, so the turn is always free when it is asked for: the
//! order of `--threads 1` is that of the default executor.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

use super::{current_task_key, lock};

/// The state of an actor's turn.
#[derive(Default)]
struct Turn {
    /// the task that holds the turn (its key, [`current_task_key`]), if any
    owner: Option<usize>,
    /// tasks waiting for the turn, in arrival order
    waiting: VecDeque<(usize, Waker)>,
}

/// An actor's serial executor: who holds its turn, and who waits for it.
#[derive(Default)]
pub struct ActorQueue {
    turn: Mutex<Turn>,
}

impl ActorQueue {
    pub const fn new() -> Self {
        ActorQueue { turn: Mutex::new(Turn { owner: None, waiting: VecDeque::new() }) }
    }

    /// Takes the turn for task `me`: `Some(true)` when it was free, `Some(false)` when `me`
    /// holds it already (reentrancy), `None` when another task holds it (`me` then waits, and is
    /// woken when it is given back).
    fn acquire(&self, me: usize, cx: &mut Context<'_>) -> Option<bool> {
        let mut t = lock(&self.turn);
        match t.owner {
            None => {
                t.owner = Some(me);
                if !t.waiting.is_empty() {
                    t.waiting.retain(|(k, _)| *k != me);
                }
                Some(true)
            }
            Some(o) if o == me => Some(false),
            Some(_) => {
                match t.waiting.iter_mut().find(|(k, _)| *k == me) {
                    Some((_, w)) => w.clone_from(cx.waker()),
                    None => t.waiting.push_back((me, cx.waker().clone())),
                }
                None
            }
        }
    }

    /// Gives the turn back and wakes the first waiting task.
    fn release(&self) {
        let next = {
            let mut t = lock(&self.turn);
            t.owner = None;
            t.waiting.front().map(|(_, w)| w.clone())
        };
        if let Some(w) = next {
            w.wake();
        }
    }
}

/// Something with an [`ActorQueue`]: an actor's storage (the compiler implements it), a
/// reference or an `Arc` to one, or a queue itself (a global actor's, [`global_actor`]).
pub trait Actor {
    fn actor_queue(&self) -> &ActorQueue;
}

impl Actor for ActorQueue {
    #[inline]
    fn actor_queue(&self) -> &ActorQueue {
        self
    }
}

impl<A: Actor + ?Sized> Actor for &A {
    #[inline]
    fn actor_queue(&self) -> &ActorQueue {
        (**self).actor_queue()
    }
}

impl<A: Actor + ?Sized> Actor for Arc<A> {
    #[inline]
    fn actor_queue(&self) -> &ActorQueue {
        (**self).actor_queue()
    }
}

/// Runs `body` isolated to `actor`: each poll of `body` holds the actor's turn, which is given
/// back whenever `body` suspends (Swift's reentrancy). The body of an actor's `async` method is
/// `isolated(self, async move { … }).await`.
pub async fn isolated<A: Actor, F: Future>(actor: A, body: F) -> F::Output {
    let mut body = pin!(body);
    std::future::poll_fn(move |cx| {
        let q = actor.actor_queue();
        let Some(took) = q.acquire(current_task_key(), cx) else { return Poll::Pending };
        let r = body.as_mut().poll(cx);
        if took {
            q.release();
        }
        r
    })
    .await
}

/// Holds an actor's turn for a synchronous access from outside ([`enter`]); gives it back when
/// dropped.
pub struct ActorGuard<'a> {
    queue: Option<&'a ActorQueue>,
}

impl Drop for ActorGuard<'_> {
    fn drop(&mut self) {
        if let Some(q) = self.queue {
            q.release();
        }
    }
}

/// `await a.m()` for a synchronous method `m` of actor `a` (and `await a.p`, and a synchronous
/// function or variable of a global actor): `{ let _g = enter(&a).await; a.m() }`. The task waits
/// for the actor's turn and holds it while the guard lives.
pub fn enter<A: Actor + ?Sized>(actor: &A) -> impl Future<Output = ActorGuard<'_>> {
    let q = actor.actor_queue();
    std::future::poll_fn(move |cx| match q.acquire(current_task_key(), cx) {
        None => Poll::Pending,
        Some(true) => Poll::Ready(ActorGuard { queue: Some(q) }),
        Some(false) => Poll::Ready(ActorGuard { queue: None }),
    })
}

/// The queue of global actor `name` (`@globalActor actor Ledger` is `global_actor("Ledger")`),
/// made on first use and kept for the life of the program. `MainActor` does not have one: its
/// code runs on the main thread ([`super::hop_main`]).
pub fn global_actor(name: &'static str) -> &'static ActorQueue {
    static QUEUES: OnceLock<Mutex<Vec<(&'static str, &'static ActorQueue)>>> = OnceLock::new();
    let mut qs = lock(QUEUES.get_or_init(Default::default));
    if let Some((_, q)) = qs.iter().find(|(n, _)| *n == name) {
        return q;
    }
    let q: &'static ActorQueue = Box::leak(Box::new(ActorQueue::new()));
    qs.push((name, q));
    q
}

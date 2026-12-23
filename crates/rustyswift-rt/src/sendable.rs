//! Swift's `Sendable` while every task runs on one thread
//! (docs/design/proposals/multithreaded-concurrency.md §3).
//!
//! `T: Sendable` lowers to `T: SwiftSendable`, an auto trait, so a struct, enum, tuple or
//! collection is Sendable exactly when everything it stores is, as Swift infers. It is not
//! Rust's `Send + Sync` yet: actors are `Rc`s until the threaded runtime (stage 4), and the
//! runtime's task handles and continuations hold `Rc`s, but Swift counts all of them Sendable.
//! What is not Sendable:
//! - a class object that is not a `Sendable` class: every class stores a [`SelfRef`], which is
//!   `!SwiftSendable` (a `Sendable` class stores a `SendableSelfRef`; an actor's storage
//!   implements the trait explicitly, emitted by the compiler);
//! - a trait object, unless it names `SwiftSendable` (a closure that is not `@Sendable`, an
//!   `any P` whose protocol does not refine `Sendable`).

use crate::class::SelfRef;

/// A value Swift counts as `Sendable` (see the module docs).
#[diagnostic::on_unimplemented(
    message = "type '{Self}' does not conform to the 'Sendable' protocol",
    label = "'{Self}' is not 'Sendable'"
)]
pub auto trait SwiftSendable {}

impl<T: ?Sized> !SwiftSendable for SelfRef<T> {}

// Sendable in Swift: a task handle and the continuations, which share their state through `Rc`s
// on one thread.
impl<T> SwiftSendable for crate::task::Task<T> {}
impl<T> SwiftSendable for crate::task::stream::Continuation<T> {}
#[cfg(feature = "mt")]
impl<T> SwiftSendable for crate::task::stream::ThrowingContinuation<T> {}
impl<T> SwiftSendable for crate::task::stream::CheckedContinuation<T> {}

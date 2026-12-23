//! Swift concurrency: a single-threaded, deterministic executor (`std` only, no `unsafe`).
//!
//! The compiler lowers `async func` to `async fn` and `await e` to `e.await`. Code that awaits at
//! the top level, or an `@main` type with `static func main() async`, runs inside
//! [`block_on`]. Generated code only calls the functions of this module, never an executor
//! type, so another backend could provide the same entry points (`docs/DESIGN.md`,
//! "Concurrency").
//!
//! **Scheduling.**
//! - Ready tasks run in FIFO order on the calling thread.
//! - A task gives up the thread only at an `.await` that returns `Pending`.
//! - A timer (`Task.sleep`) fires only when no task is ready. Timers fire one at a time, in
//!   `(deadline, registration order)` order. Before firing, the executor waits in real time
//!   until the deadline if it is still in the future.
//!
//! So the interleaving of tasks never depends on how fast the machine is, and every run of a
//! program prints the same output.
//!
//! **Deadlock.** If the main task is waiting while no task is ready and no timer is pending,
//! nothing can ever resume it. Swift hangs in that case; rustyswift traps.
//!
//! **Wakers.** Each task has one `Arc<TaskWaker>` (`std::task::Wake`). Waking pushes the
//! task's id onto the shared ready queue, once until the task is polled again. The futures
//! themselves stay on this thread, in a thread-local table, so they need not be `Send`.
//!
//! **The threaded executor.** Built with the `mt` feature (`rustyswiftc --threads N` links that
//! build of the runtime), `task::mt` replaces this executor under the same names: tasks run on `N`
//! worker threads, and `--threads 1` keeps the order described above
//! (docs/design/proposals/multithreaded-concurrency.md). The default build does not compile it,
//! so programs built without `--threads` get exactly the code they got before.

#![forbid(unsafe_code)]

pub mod local;
pub mod ops;
pub mod stream;
pub use local::{task_local_get, with_task_local, with_task_local_async};
pub use stream::{
    AsyncIteratorProtocol, AsyncSequence, AsyncStream, AsyncStreamIterator, AsyncThrowingStream, AsyncThrowingStreamIterator, BufferingPolicy, CheckedContinuation, Continuation, Termination, ThrowingTermination, YieldResult, with_checked_continuation,
    with_checked_throwing_continuation,
};
#[cfg(feature = "mt")]
pub use stream::ThrowingContinuation;

// The single-threaded executor (the default). Its code is unchanged by the threaded one, which
// replaces it when the runtime is built with the `mt` feature.
#[cfg(not(feature = "mt"))]
include!("st.rs");

#[cfg(feature = "mt")]
pub mod mt;
#[cfg(feature = "mt")]
pub use mt::*;

/// Swift `CancellationError`: thrown by `Task.checkCancellation()` and by a cancelled
/// `Task.sleep`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CancellationError;

impl std::fmt::Display for CancellationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CancellationError()")
    }
}

impl std::error::Error for CancellationError {}

impl CancellationError {
    /// `CancellationError()`: an operation that notices cancellation in its own way throws one.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        CancellationError
    }
}

impl crate::SwiftDescription for CancellationError {
    fn description(&self) -> String {
        "CancellationError()".into()
    }
}

//! Task-local values (`@TaskLocal static var id: Int = 0`, `$id.withValue(v) { … }`).
//!
//! A task-local is named by a key, the `static var`'s global cell (`Trace__static__id`), and its
//! default value is that cell's value. The bindings in effect are a persistent list, newest
//! first, in a thread-local: `withValue` pushes one for the duration of its body and then
//! restores the list, so bindings nest.
//!
//! The thread-local is a field of the program's own static of global cells (`__tsG_<crate>`,
//! present only when the program declares a task-local value), reached through a zero-sized
//! [`Cell`] the compiler emits beside it (`__TsTaskLocals`): the runtime has no static of its
//! own for them, so a program without task-local values gets exactly the machine code it got
//! before (a new static in the runtime changes how the runtime itself is compiled).
//!
//! Each task has its own list. When a program has task-local values, the compiler wraps the body
//! of every task it starts in [`inherit`] (`Task { … }`, `async let`, a group's child), which
//! takes the creating task's list (an `Rc` copy: later bindings in either task do not show in
//! the other), or in [`detach`] (`Task.detached { … }`), which starts with none. The wrapper
//! installs the task's list in the thread-local while the task is polled and takes it back,
//! with whatever the task bound meanwhile, when the task suspends. The main task, and code that
//! runs in no task, use the thread-local's list directly. The executor is unchanged.

use std::any::Any;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
#[cfg(not(feature = "mt"))]
use std::rc::Rc;
#[cfg(feature = "mt")]
use std::sync::Arc as Rc;
use std::task::{Context, Poll};

/// A value a task-local can hold. In the threaded runtime (`mt`) a task's bindings move between
/// threads with it, so the value must be `Send + Sync` (Swift requires a `@TaskLocal`'s value to
/// be `Sendable`).
#[cfg(not(feature = "mt"))]
pub trait TaskLocalValue: Any {}
#[cfg(not(feature = "mt"))]
impl<T: Any> TaskLocalValue for T {}
#[cfg(feature = "mt")]
pub trait TaskLocalValue: Any + Send + Sync {}
#[cfg(feature = "mt")]
impl<T: Any + Send + Sync> TaskLocalValue for T {}

#[cfg(not(feature = "mt"))]
type AnyValue = dyn Any;
#[cfg(feature = "mt")]
type AnyValue = dyn Any + Send + Sync;

/// The task-local bindings of one task, newest first.
#[derive(Clone, Default)]
pub struct TaskLocals(Option<Rc<Binding>>);

impl TaskLocals {
    /// No bindings (the initial value of the program's thread-local).
    pub const EMPTY: TaskLocals = TaskLocals(None);
}

/// The program's thread-local of the bindings in effect (`__TsTaskLocals`, a unit struct).
pub trait Cell: Copy + Unpin + 'static {
    fn with<R>(self, f: impl FnOnce(&RefCell<TaskLocals>) -> R) -> R;
}

pub struct Binding {
    key: &'static str,
    value: Rc<AnyValue>,
    next: TaskLocals,
}

impl TaskLocals {
    #[inline]
    fn find(&self, key: &str) -> Option<Rc<AnyValue>> {
        let mut cur = self.0.as_ref();
        while let Some(b) = cur {
            if b.key == key {
                return Some(b.value.clone());
            }
            cur = b.next.0.as_ref();
        }
        None
    }
}

#[inline]
fn current(cell: impl Cell) -> TaskLocals {
    cell.with(|c| c.borrow().clone())
}

#[inline]
fn replace(cell: impl Cell, l: TaskLocals) -> TaskLocals {
    cell.with(|c| c.replace(l))
}

/// Reading a task-local: the value bound innermost in the running task, else `default()`
/// (the declaration's value).
pub fn task_local_get<T: Clone + 'static>(cell: impl Cell, key: &'static str, default: impl FnOnce() -> T) -> T {
    match current(cell).find(key) {
        Some(v) => v.downcast_ref::<T>().cloned().unwrap_or_else(|| panic!("Fatal error: task-local '{key}' holds a value of another type")),
        None => default(),
    }
}

/// Puts `prev` back when dropped: at the end of a `withValue` body, also by a trap's unwinding
/// or a dropped future.
struct Restore<C: Cell>(C, TaskLocals);

impl<C: Cell> Drop for Restore<C> {
    #[inline]
    fn drop(&mut self) {
        replace(self.0, std::mem::take(&mut self.1));
    }
}

/// Binds `key` to `value` on top of the current bindings; the guard restores them.
#[inline]
fn push<C: Cell>(cell: C, key: &'static str, value: Rc<AnyValue>) -> Restore<C> {
    let prev = current(cell);
    replace(cell, TaskLocals(Some(Rc::new(Binding { key, value, next: prev.clone() }))));
    Restore(cell, prev)
}

/// `$x.withValue(v) { body }` with a synchronous body: `body` runs with `x` bound to `v`.
pub fn with_task_local<T: TaskLocalValue, R>(cell: impl Cell, key: &'static str, value: T, body: impl FnOnce() -> R) -> R {
    let _restore = push(cell, key, Rc::new(value));
    body()
}

/// `await $x.withValue(v) { body }` with an `async` body. The binding belongs to the task that
/// awaits this future: while the body is suspended, the task's [`Scoped`] wrapper holds it, so
/// other tasks do not see it.
pub async fn with_task_local_async<T: TaskLocalValue, R>(cell: impl Cell, key: &'static str, value: T, body: impl AsyncFnOnce() -> R) -> R {
    let restore = push(cell, key, Rc::new(value));
    let r = body().await;
    drop(restore);
    r
}

/// A task's body with the task's own bindings, installed while it is polled.
pub struct Scoped<C, F> {
    cell: C,
    locals: TaskLocals,
    body: Pin<Box<F>>,
}

impl<C: Cell, F: Future> Future for Scoped<C, F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        // (`Scoped` is `Unpin`: the body is boxed)
        let this = &mut *self;
        let outer = Restore(this.cell, replace(this.cell, std::mem::take(&mut this.locals)));
        let r = this.body.as_mut().poll(cx);
        this.locals = replace(this.cell, TaskLocals(None));
        drop(outer);
        r
    }
}

/// The body of a task that inherits the creating task's bindings (`Task { … }`, `async let`,
/// a group's child).
pub fn inherit<C: Cell, F: Future>(cell: C, body: F) -> Scoped<C, F> {
    Scoped { cell, locals: current(cell), body: Box::pin(body) }
}

/// The body of a task that starts without bindings (`Task.detached { … }`).
pub fn detach<C: Cell, F: Future>(cell: C, body: F) -> Scoped<C, F> {
    Scoped { cell, locals: TaskLocals(None), body: Box::pin(body) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Task, block_on, yield_now};

    thread_local! {
        static L: RefCell<TaskLocals> = const { RefCell::new(TaskLocals::EMPTY) };
    }
    #[derive(Clone, Copy)]
    struct C;
    impl Cell for C {
        fn with<R>(self, f: impl FnOnce(&RefCell<TaskLocals>) -> R) -> R {
            L.with(f)
        }
    }

    #[test]
    fn nesting_and_default() {
        assert_eq!(task_local_get(C, "k", || 0i64), 0);
        let r = with_task_local(C, "k", 1i64, || {
            let inner = with_task_local(C, "k", 2i64, || task_local_get(C, "k", || 0i64));
            (inner, task_local_get(C, "k", || 0i64))
        });
        assert_eq!(r, (2, 1));
        assert_eq!(task_local_get(C, "k", || 0i64), 0);
    }

    #[test]
    fn inherited_by_tasks_not_detached() {
        block_on(async {
            with_task_local_async(C, "id", 7i64, async || {
                let child = Task::spawn(inherit(C, async { task_local_get(C, "id", || 0i64) }));
                let detached = Task::detached(detach(C, async { task_local_get(C, "id", || 0i64) }));
                yield_now().await;
                assert_eq!(child.value().await, 7);
                assert_eq!(detached.value().await, 0);
            })
            .await;
            assert_eq!(task_local_get(C, "id", || 0i64), 0);
        });
    }

    #[test]
    fn bindings_are_per_task() {
        block_on(async {
            let other = Task::spawn(inherit(C, async {
                let before = task_local_get(C, "id", || 0i64);
                // a binding alive across this task's suspension does not reach the main task
                with_task_local_async(C, "id", 2i64, async || {
                    yield_now().await;
                    yield_now().await;
                })
                .await;
                yield_now().await;
                (before, task_local_get(C, "id", || 0i64))
            }));
            // the main task's binding, alive across a suspension, does not reach `other`
            with_task_local_async(C, "id", 1i64, async || {
                yield_now().await;
                assert_eq!(task_local_get(C, "id", || 0i64), 1);
                yield_now().await;
                assert_eq!(task_local_get(C, "id", || 0i64), 1);
            })
            .await;
            assert_eq!(other.value().await, (0, 0));
            assert_eq!(task_local_get(C, "id", || 0i64), 0);
        });
    }
}

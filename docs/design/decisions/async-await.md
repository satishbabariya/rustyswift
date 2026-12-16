# async/await, tasks and actors: design

**Status:** proposed. Nothing in this note is implemented beyond what exists today:
- `async func` already lowers to a Rust `async fn`;
- `await e` already lowers to `e.await`;
- `@Sendable` is parsed and ignored;
- `alloc_sendable` exists in `tswift-rt/src/class.rs`.

There is no executor, so nothing async can run yet. The book lists this as "no executor or
top-level `await` yet".

**Goal:** Swift's structured concurrency, built so that it can be tested here:
- `async`/`await`;
- `async let`;
- `Task`;
- task groups;
- cancellation and `Task.sleep`;
- actors.

It needs no dependencies, runs on one thread by default, and is deterministic, so test outputs
are stable.

## 0. Decisions at a glance

| Question | Decision |
|---|---|
| `async func f() -> T` | `async fn f() -> T`. A protocol requirement is `fn f(&self) -> impl Future<Output = T>`. |
| `async throws` | `async fn f() -> Result<T, E>`. The `throws` lowering is unchanged inside the future. |
| `await e` / `try await e` | `e.await` / `e.await?`. Errors propagate through the existing `try` machinery. |
| Runtime coupling | Generated code calls only `::tswift_rt::task::*`. It never names an executor. |
| Executor | A single-threaded, FIFO, deterministic executor in `tswift-rt/src/task/`, using only `std`. |
| Entry point | Async top-level code, or `@main … static func main() async`, becomes `fn main() { ::tswift_rt::task::block_on(async move { … }) }`. |
| `Task { … }` | `::tswift_rt::task::Task::spawn(async move { … })`, which returns a `Task<T, E>` handle (`Rc`). |
| `async let x = e` | `let x = ::tswift_rt::task::spawn_child(async move { e });`. A use of `await x` is `x.join().await`. |
| Task groups | `with_task_group(async move \|group\| { … })`. `group.addTask` → `group.add_task(async move { … })`. `for await r in group` → `while let Some(r) = group.next().await`. |
| Cancellation | Cooperative. Each task has a flag. The flag is checked by `Task.isCancelled`, `Task.checkCancellation()`, `Task.sleep`, and by `next()` in a group. |
| Actors | The class lowering (`Rc<storage>` + `Field<T>` per `var`), plus isolation checks at compile time. On one thread, the executor already serializes every access between suspension points. |
| `@MainActor` | Accepted. With the single-threaded executor everything runs on the main thread, so it changes nothing. `MainActor.run { }` runs its closure. |
| `Sendable` | Not needed for soundness on one thread, so not checked in v1. Once a multi-threaded runtime is plugged in, `Send` bounds on `spawn` give the checks. Sendable classes become `Arc` (`classes.md` §17). |
| tokio | Optional, later. It plugs in through `tswift.toml` / `--deps` as a different backend behind the same `task::*` calls (§2.4). |

## 1. Lowering

### 1.1 Functions, methods, closures

- `async func f(x: Int) async -> T`
  - lowers to `async fn f(x: i64) -> T` (this exists today; `rb.fn_(…, is_async, …)`).
  - Methods and `init`s also lower to `async fn`, in inherent impls and in conformance impls.
- A protocol requirement `func load() async -> Data`
  - lowers to `fn load(&self) -> impl Future<Output = Data>` in the trait.
  - A conformer's `async fn` satisfies it.
  - `any P` with an async requirement is not dyn-compatible. That is a v1 error: "a protocol with `async` requirements cannot be used as `any P` yet". The fix later is `Pin<Box<dyn Future>>` forwarders.
- `async throws`
  - lowers to `async fn f() -> Result<T, E>`.
  - The body is lowered as today (`Ok(...)` wrapping, `?`, the `do`/`catch` labels). It simply runs inside the future.
- `await e` → `e.await`.
- `try await f()` → `f().await?`.
  - The existing `try` lowering already wraps the callee's `Result`; `await` applies to the call first.
  - `try? await f()`, `try! await f()` and `do { try await … } catch` reuse the existing `try?`/`try!`/`do` paths, with the operand awaited first.
- `await` on a synchronous call is a no-op, so no `.await` is emitted. This is what Swift requires for a cross-actor call to a synchronous method (§3). It needs `FuncInfo::is_async`, a new index field set from `effects.is_async`.
- Closures:
  - A closure literal passed where an async function type is expected, such as `Task`, `addTask`, or a parameter of type `() async -> T`, is lowered as an `async move { … }` block when the callee is a runtime entry point (`Task`, `addTask`, `async let`).
  - A user function parameter `() async -> T` is `impl AsyncFnMut() -> T` in parameter position. `AsyncFn*` is stable in the pinned toolchain.
  - A stored async closure (`Rc<dyn Fn() -> Pin<Box<dyn Future<Output = T>>>>`) is deferred (§6).

### 1.2 Entry points

- **Top-level code.** If any top-level statement contains `await`, `async let`, `for await`, `Task {` or a task group, the synthesized `main` is `fn main() { ::tswift_rt::task::block_on(async move { <statements> }) }`. The check is a syntactic walk, as for `count_returns`. Today's top-level `try` handling stays inside the block.
- **`@main` with `static func main() async [throws]`.** This lowers to `fn main() { ::tswift_rt::task::block_on(App::main()) }`. A throwing `main` goes through the existing unhandled-error path (`Fatal error: Error raised at top level: …`).
- **When `main` returns.** As in Swift, the program exits and unfinished unstructured tasks are dropped. `block_on` returns as soon as the main future completes.

### 1.3 Tasks

| Swift | Lowering |
|---|---|
| `let t = Task { body }` | `let t = ::tswift_rt::task::Task::spawn(async move { body })` (the body's `throws` makes it `Task<T, E>`) |
| `Task.detached { body }` | the same on one thread (no inherited priority or task-locals to drop) |
| `await t.value` / `try await t.value` | `t.value().await` (returns `T`, or `Result<T, E>` for a throwing task) |
| `t.cancel()` | `t.cancel()` |
| `Task.isCancelled` | `::tswift_rt::task::is_cancelled()` (the *current* task's flag) |
| `try Task.checkCancellation()` | `::tswift_rt::task::check_cancellation()?` (`Result<(), CancellationError>`) |
| `try await Task.sleep(nanoseconds: n)` / `Task.sleep(for: .milliseconds(n))` | `::tswift_rt::task::sleep_ns(n).await?` |
| `await Task.yield()` | `::tswift_rt::task::yield_now().await` |

A `Task` body captures by `move`, as every escaping closure in tswift already does
("Closures do not share captured variables"). Swift 6 rejects mutating a captured `var` inside
a `Task` ("mutation of captured var 'x' in concurrently-executing code"). tswift reports the same
error rather than silently mutating a copy.

### 1.4 `async let`

```swift
async let a = fetch(1)
async let b = fetch(2)
let total = await a + b
```

lowers to

```rust
let a = ::tswift_rt::task::spawn_child(async move { fetch(1).await });
let b = ::tswift_rt::task::spawn_child(async move { fetch(2).await });
let total = a.join().await + b.join().await;
```

- `spawn_child` registers the child with the current task. When the scope ends, a child that is still running is cancelled and awaited, which is Swift's implicit await of unawaited `async let`. This is done by `Drop` on the handle: it cancels the child, and `block_on`/the parent's scope drains it.
- `async let` with `try` awaits as `a.join().await?`.
- A pattern `async let (x, y) = …` is deferred.

### 1.5 Task groups

```swift
let sum = await withTaskGroup(of: Int.self) { group in
    for i in 1...3 { group.addTask { await square(i) } }
    var s = 0
    for await v in group { s += v }
    return s
}
```

lowers to

```rust
let sum = ::tswift_rt::task::with_task_group::<i64, _, _>(async move |group| {
    for i in 1..=3 { group.add_task(async move { square(i).await }); }
    let mut s = 0;
    while let Some(v) = group.next().await { s += v; }
    s
}).await;
```

- `TaskGroup<T>` is an `Rc` handle, so the body can hold it by value and closures can clone it.
- `with_task_group` awaits every child that is still running before it returns, so the group is structured.
- `withThrowingTaskGroup` uses `ThrowingTaskGroup<T, E>`:
  - `next()` returns `Result<Option<T>, E>`;
  - the first error cancels the other children, then propagates;
  - `for try await v in group` → `while let Some(v) = group.next().await? { … }`.
- Supported: `addTask`, `next`, `waitForAll`, `cancelAll`, `isEmpty`, and `for await` over the group.
- Deferred: `addTaskUnlessCancelled` and the discarding groups.

Results arrive in **completion order**. That order is deterministic here (§2.2) but not in Swift,
so conformance programs must only print order-independent results: sums, sorted arrays, counts.

### 1.6 `for await`

In v1, `for await` works over task groups only, through `next()`. A user `AsyncSequence`
conformance and `AsyncStream` are deferred (§6). Their lowering would be
`while let Some(x) = it.next().await`, with `AsyncIteratorProtocol` mapped to a runtime trait.

## 2. Executor (`tswift-rt/src/task/`, std only)

### 2.1 Structure

- **Tasks** live in a thread-local slab: `RefCell<Vec<Option<TaskSlot>>>`. Each slot holds:
  - `Pin<Box<dyn Future<Output = ()>>>`, the user future wrapped so that it stores its output in the handle;
  - a cancellation flag (`Cell<bool>`);
  - its parent id and child ids, for `async let` and groups.
- **The run queue** is an `Arc<Mutex<VecDeque<usize>>>` of task ids.
  - Wakers are `Arc<TaskWaker { id, queue }>` through `std::task::Wake`. Wakers must be `Send + Sync`; the futures themselves need not be, because they never leave the slab's thread.
  - A wake pushes the id once: a `woken: AtomicBool` deduplicates.
- **The current task** is a thread-local `Cell<Option<usize>>`, set around each `poll`. `is_cancelled()`, `spawn_child` and `check_cancellation()` read it.
- **Timers** are a `BinaryHeap<Reverse<(Instant, u64 seq, Waker)>>`. `sleep_ns` registers a deadline and returns `Pending`. When it is polled again after the deadline, or after cancellation, it returns `Ok(())` or `Err(CancellationError)`.
- **`block_on(main)`** loop:
  1. Poll `main` when it is woken.
  2. Run the queue in FIFO order.
  3. When the queue is empty, wake expired timers. If none have expired, `thread::sleep` until the earliest deadline.
  4. Return when `main` completes.
- **Deadlock.** If `main` is pending, the queue is empty and there are no timers, nothing can ever run again. Swift would hang. tswift traps: `Fatal error: all tasks are suspended; nothing can resume them`. This is a deviation, chosen because a hung test is worse than a trap.

### 2.2 Determinism

- FIFO polling, timers ordered by `(deadline, sequence)`, and one thread make every run of a program print the same output.
- This is a guarantee of tswift, not of Swift. The book will say so, and the conformance rule in §1.5 applies.

### 2.3 Runtime-agnostic code generation

Generated code uses only these, and never a type from an executor:
- `task::{block_on, Task, spawn_child, with_task_group, with_throwing_task_group, sleep_ns, yield_now, is_cancelled, check_cancellation, CancellationError}`;
- the actor helpers in §3.

Every future the compiler produces is plain Rust `async`. So the same generated crate can run
on another backend if that backend implements those entry points.

### 2.4 Plugging in tokio (optional, last phase)

- `tswift.toml`: `[async] runtime = "tokio"`, with the `[rust] deps` Cargo package listing `tokio = { features = ["rt", "time"] }`. Or the CLI flag `--async-runtime tokio` together with `--deps`.
- The compiler then emits this `main`:
  - `::tswift_rt::task::install(::tswift_rt::task::Backend { spawn_local, sleep, … })` with closures over `tokio::task::spawn_local` and `tokio::time::sleep`;
  - then `tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(LocalSet::new().run_until(main_future))`.
- `tswift-rt` keeps no dependency on tokio: `Backend` is a struct of `fn` pointers / boxed closures, and the built-in executor is the default `Backend`.
- **Test:** an interop test with a vendored tokio would need network access to build, so this phase is gated on the deps cache. Its test is `tests/interop/async_tokio`. It is skipped, not failed, when the crate is unavailable, as `tests/interop` already does for missing crates.

## 3. Actors

```swift
actor Counter {
    var value = 0
    func increment() -> Int { value += 1; return value }
}
let c = Counter()
print(await c.increment())
```

- **Representation.**
  - An actor lowers exactly like a final class (`classes.md`): the Swift type `Counter` is `Rc<Counter>`, each `var` is a `Field<T>`, and methods take `&self`.
  - `deinit`, identity (`===`) and printing (`main.Counter`) work as they do for classes.
- **Why no lock or queue.** With the single-threaded executor, no two tasks run at the same time, and a task gives up the thread only at an `await`. That gives exactly Swift's actor guarantees:
  - accesses between suspension points are exclusive;
  - actors are re-entrant across `await`.
  - `Field<T>` still traps on overlapping accesses within one task.
- **Isolation, checked at compile time** (Swift's rules, Swift's wording):
  - From outside the actor, reading a stored `var` requires `await`; mutating it is an error: "actor-isolated property 'value' can not be mutated from a nonisolated context".
  - A call to an actor method from outside must be marked `await`: "expression is 'async' but is not marked with 'await'". The note says "calls to instance method 'increment()' from outside of its actor context are implicitly asynchronous". The `await` is then dropped in lowering (§1.1).
  - Inside the actor (`self`), access is synchronous.
  - `nonisolated func` is accepted and skips the checks.
  - "From outside" means a receiver of actor type that is not `self`. The lowering's `type_of` decides this. If the type is unknown, no check is made; the program then runs correctly, it just isn't rejected the way Swift would reject it.
- **`@MainActor`**
  - On a type, function or closure, it is accepted and has no effect, because every task runs on the main thread.
  - `await MainActor.run { … }` runs the closure.
  - Deviation: no main-actor isolation errors in v1.
- **Multi-threaded actors** (`Arc` storage + `Mutex`, or a serial queue on a thread pool) only make sense together with a multi-threaded backend. They are deferred with it (§6).

## 4. `Sendable` and classes

- **Today.** Class objects are `Rc` (`!Send`). `classes.md` §17 specifies `Arc` for a `final class C: Sendable` whose stored properties are all `let`s of `Sendable` types. `alloc_sendable` exists, but the lowering does not use it yet. That lowering is the roadmap item "Sendable classes (Arc)".
- **With the single-threaded executor.** Nothing crosses a thread. `Task { }` can capture `Rc` classes, which Swift 6 also allows in many region-isolated cases. So v1 does not check `Sendable`: it accepts `Sendable`, `@Sendable` and `@unchecked Sendable`, and ignores them.
- **With a multi-threaded backend** (deferred):
  - `spawn` requires `Send + 'static`, and rustc enforces it.
  - The rewriter turns rustc's "`Rc<C>` cannot be sent between threads safely" / "future cannot be sent between threads safely" into Swift's "capture of 'c' with non-sendable type 'C' in a `@Sendable` closure".
  - Sendable classes then become `Arc` per §17, and actors become `Arc` + lock.
  - Building §17 first is a prerequisite for that phase, not for v1.

## 5. Effects

- **`async throws`.** `Result` inside the future (§1.1). A function can be `async`, `throws`, typed `throws(E)`, or any combination; the error type rules are the existing ones.
- **Ordering of `try` and `await`.**
  - Swift requires `try await`, in that order. `await try f()` is an error: "'try' must precede 'await'".
  - `try` covers the awaited call, so the lowering is `f().await?`, never `f()?.await`.
- **Cancellation.**
  - Cancellation is cooperative and does not stop a task by itself.
  - `cancel()` sets the flag on the task and, recursively, on its `async let` children and group children.
  - `Task.isCancelled` and `check_cancellation` read the flag. `Task.sleep` wakes early and throws `CancellationError`.
  - A cancelled group's `addTask` still adds the task, as in Swift, and that task sees the flag set.
  - `CancellationError` prints as `CancellationError()`.
- **`Task.sleep`.**
  - Real time (`Instant`), so tests use milliseconds.
  - Ordering among sleepers is by deadline, then by the order `sleep` was called, so equal deadlines finish in call order.
  - The non-throwing `Task.sleep(_:)` overloads are deferred; v1 has `sleep(nanoseconds:)` and `sleep(for: .milliseconds/.seconds)`.

## 6. Scope

**v1, in five PRs, each with tests:**
1. **Executor and entry points.**
   - Executor: `block_on`, slab, wakers, timers, deadlock trap.
   - Top-level `await`; `@main` with `async main`.
   - `try await` lowering; `FuncInfo::is_async`; the async diagnostics (§7).
2. **Tasks.**
   - `Task {}` / `Task.detached`, `value`, `cancel`.
   - `isCancelled`, `checkCancellation`, `sleep`, `yield`.
   - `async let`.
3. **Task groups.**
   - `withTaskGroup`, `withThrowingTaskGroup`.
   - `addTask`, `next`, `for await` / `for try await` over a group, `waitForAll`, `cancelAll`.
4. **Actors.**
   - `actor` lowering and isolation checks; `nonisolated`.
   - `@MainActor` accepted; `MainActor.run`.
5. **Async protocol requirements and closure parameters.**
   - Protocol requirements (`impl Future`).
   - `AsyncFnMut` parameters.
   - Book chapter "Concurrency" and differences entries.

**Deferred:**
- `AsyncSequence` conformances, `AsyncStream`, continuations (`withCheckedContinuation`);
- task-local values, priorities (parsed and ignored), `addTaskUnlessCancelled`, discarding groups;
- stored async closures; `any P` with async requirements; async properties (`var x: T { get async }`); `async let` tuple patterns;
- global actors other than `@MainActor`; distributed actors;
- multi-threaded execution: `Arc` actors, Sendable classes as `Arc` (§4), `Sendable` checking;
- the tokio backend (§2.4).

## 7. Diagnostics

The lowering reports these itself, before rustc sees the code. They are worded after Swift's
diagnostics. The `tests/fail` programs check the key phrase in each.

| Situation | Message |
|---|---|
| async call (or `await`) inside a synchronous function | `'async' call in a function that does not support concurrency` |
| async call without `await` | `expression is 'async' but is not marked with 'await'` |
| `await try f()` | `'try' must precede 'await'` |
| mutating an actor's property from outside | `actor-isolated property 'value' can not be mutated from a nonisolated context` |
| calling an actor method from outside without `await` | `expression is 'async' but is not marked with 'await'`, plus a note naming the method |
| mutating a captured `var` in `Task { }` / `addTask` | `mutation of captured var 'x' in concurrently-executing code` |
| `any P` with an async requirement | `a protocol with 'async' requirements cannot be used as 'any P' yet` |

Rust errors that could leak are rewritten:
- "`await` is only allowed inside `async` functions and blocks": already prevented by the first check;
- "`impl Future` is not a `Copy`": a moved task handle; reported as a Swift-style move error, like other values.

`tests/fail` programs assert, through `// not-error:`, that the words `Future`, `Pin` and `poll`
never appear.

## 8. Test plan

**Runtime unit tests** (`crates/tswift-rt/tests/task.rs`), hand-lowered as `tests/classes.rs` does for classes:
- FIFO order of spawned tasks;
- wake deduplication;
- timer ordering, including equal deadlines;
- cancellation propagation to children;
- `async let` drop-cancel;
- group completion order and the error-cancels-siblings rule;
- the deadlock trap (`#[should_panic]`).

**`tests/run` programs** (exact output; deterministic per §2.2):

| Program | Covers |
|---|---|
| `async_basic` | async funcs and methods, `await` in expressions, top-level `await` |
| `async_main` | `@main struct App { static func main() async throws }`, including an unhandled error |
| `async_throws` | `try await`, `do/catch` around awaits, `try?`/`try!` with `await`, typed throws |
| `task_value_cancel` | `Task {}` value, `cancel()`, `isCancelled`, `checkCancellation`, `CancellationError` |
| `task_sleep_order` | sleepers with different and equal deadlines; `Task.yield` interleaving |
| `async_let` | concurrent children, implicit cancellation of unawaited children at scope end |
| `task_group` | sum and sorted results, `waitForAll`, `cancelAll`; a throwing group that cancels siblings |
| `actor_counter` | actor state across tasks, re-entrancy across `await`, `nonisolated` |
| `main_actor` | `@MainActor` types and `MainActor.run` |

**`tests/fail` programs:** one per diagnostic in §7.

**Conformance programs** (`tests/conformance/211_*` on, written like rounds 2 and 3):
- 40–150 lines each, with Swift output worked out by hand.
- Only programs whose Swift output does not depend on scheduling: sequential awaits, results sorted or summed, a single actor's final state, cancellation that is observed deterministically.
- Planned topics:
  - an async pipeline with retries (`async throws`);
  - a bank actor with transfers;
  - a parallel word count with a task group (sorted output);
  - a timeout race (`sleep` vs work; the result is fixed by deadlines far apart);
  - a cancellable search;
  - `async let` fan-out and fan-in.

**Docs:**
- `docs/book/reference/concurrency.md`, with doc-tested examples;
- the "async/await" row in `differences-from-swift.md` replaced by the deviations:
  - deterministic single-threaded scheduling;
  - the deadlock trap;
  - no `Sendable` checking;
  - `@MainActor` is a no-op.

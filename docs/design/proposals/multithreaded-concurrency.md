# Proposal: multi-threaded concurrency and `Sendable` classes

**Status:** stage 1 (Sendable classes), stage 2 (synchronous `@Sendable` closures), stage 3
(the threaded executor, opt-in with `--threads N`), stage 4 (actors and global actors on the
threaded executor), stage 5 (Sendable diagnostics in Swift's wording) and stage 6 (`@unchecked
Sendable` and `nonisolated(unsafe)`) are implemented, and so are the common cases of the
optional stage 7 (region isolation's "sending … risks causing data races" errors, with
`-swift-version 6`); its tokio backend is design only. The
single-threaded, deterministic executor ([DESIGN.md](../../DESIGN.md), "Concurrency", §2) stays
the default, and no step below changes the code that programs get by default.

This note covers three things:
- what running Swift tasks on several threads would take;
- how `Sendable` maps onto Rust's `Send` and `Sync`;
- what it costs.

It ends with a staged plan. It completes DESIGN.md "Concurrency" §4 (`Sendable` and classes)
and §6 (deferred), and `classes.md` §17.

## 0. Summary

| Question | Answer |
|---|---|
| Can the current runtime run tasks on several threads? | No. Task futures, task states, class objects, actor storage, stream state and task-local bindings are all `Rc`/`RefCell`. That is sound only because everything stays on one thread, and rustc enforces it (`Rc: !Send`). |
| `Sendable` ↔ `Send`/`Sync` | A Sendable value type is `Send + Sync` through Rust's auto traits, with nothing to emit. A Sendable class is `Arc<C>`. An actor is `Arc` storage behind a serial queue. A `@Sendable` closure is `Arc<dyn Fn + Send + Sync>`. Everything else keeps `Rc` and stays on the thread that made it. |
| The gap | Swift 6's region isolation (SE-0414, `sending`) lets a non-Sendable value move into a task when nothing else can reach it any more. Rust's `Send` has no such rule. A task whose future is not `Send` therefore stays on the worker that spawned it (§4). |
| Executor | A pool of `available_parallelism()` workers. One shared run queue takes `Send` tasks, and each worker has a local queue for the rest. The main thread drains the `MainActor` queue. Each actor and global actor has a serial queue: a wrapper future takes the actor's turn on each poll and gives it back at every suspension, which keeps Swift's reentrancy (§5). |
| Determinism | Lost with more than one worker, so threading is opt-in (`--threads N`, `[async] threads = N`). The conformance and test suites stay on the single-threaded default. |
| Cost | Uncontended, on this machine (4 vCPUs): an `Arc` clone plus drop costs 15 ns, against 1 ns for `Rc`. An uncontended `Mutex` access costs 14 ns, against 0.5 ns for a `RefCell` borrow. So `Arc` for every class is ruled out; only Sendable classes, actors and `@Sendable` closures pay (§7). |
| Plan | Seven stages (§8). The first two, Sendable classes as `Arc` and `@Sendable` closures as `Arc`, are useful on one thread and change no existing program's code. |

## 1. What relies on one thread today

| Part | Representation | Why it needs one thread |
|---|---|---|
| Class objects | `Rc<C>`, each `var` a `Field<T>` (a `RefCell` with Swift's exclusivity traps) | `Rc` and `RefCell` are `!Sync`, and `Rc` is `!Send`. |
| Actors | The class lowering (DESIGN.md "Concurrency" §3), with isolation checked at compile time | No lock: on one thread no two tasks ever run at once. |
| Executor | `thread_local! EXECUTOR`, `Rc<TaskState>` (cancel flag, waker, children), futures `Pin<Box<dyn Future>>` without `Send` | It polls everything on the thread that called `block_on`. Its wakers are already `Arc<TaskWaker>` and `Send + Sync`. |
| Globals | One `#[thread_local] static __tsG_<crate>: __TsGlobals` per crate (#220, #241) | Every thread would see its own copy. |
| Task-local values | `TaskLocals(Option<Rc<Binding>>)` in a `RefCell` field of `__TsGlobals`. The `Scoped` wrapper future installs a task's bindings while it is polled. | `Rc`. The install-while-polled design itself works on any thread. |
| Stored `async` closures | `Rc<dyn Fn(..) -> AsyncFnFuture>`, with `AsyncFnFuture = Pin<Box<dyn Future>>` | Neither is `Send`. |
| `AsyncStream` | `Rc<RefCell<StreamState>>`, shared by the stream, its continuation and its iterators | The continuation is meant to be called from anywhere, so it must be `Send` once threads exist. |
| `@MainActor`, global actors | Isolation checked at compile time (`lower/isolation.rs`); no run-time effect | Every task already runs on the main thread. |

Nothing in the runtime uses `unsafe` (`#![forbid(unsafe_code)]`), and a multi-threaded version
must not either. Every claim below about soundness is rustc's to check, not ours.

## 2. Goals and non-goals

Goals:
- Swift programs that compile under Swift 6 strict concurrency run in parallel where Swift
  would run them in parallel: detached tasks, task groups, `async let`, and actors on
  different executors.
- Swift 6's data-race errors, in Swift's words, from rustc's `Send`/`Sync` errors and from the
  isolation pass that already exists.
- The default mode is unchanged: the same generated code, and the same opcodes for the 12
  benchmark binaries (the method of `stdlib-in-rustyswift.md` §2).

Non-goals:
- Swift 5 mode's permissiveness under threads. A program that races in Swift 5 is rejected in
  threaded mode, or it keeps a task on one thread (§4).
- Custom executors (`SerialExecutor`, `TaskExecutor`, SE-0392/SE-0417), task priorities as
  scheduling input, and `Distributed`.

## 3. Mapping `Sendable`

| Swift | Rust, threaded mode | Notes |
|---|---|---|
| `struct`/`enum` whose stored values are Sendable | the same type; `Send + Sync` comes from the auto traits | Swift infers `Sendable` for non-`public` value types; Rust infers it for all. Rust is more permissive for a `public` type that does not declare it, which loses no safety. |
| `T: Sendable` (constraint) | `T: Send + Sync` in threaded mode (stage 4: `SwiftSendable + Send + Sync`). Until then `T: SwiftSendable` (`rustyswift_rt::sendable`, stage 1): an auto trait, so a value type has it when what it stores does, like `Send`; no class but a Sendable class has it (every class stores a `SelfRef`, which is `!SwiftSendable`); actors, task handles and continuations implement it explicitly | A Sendable value is shared as well as moved. Without `--threads` actors are `Rc`, so they cannot be `Send`, but Swift counts them Sendable; in threaded mode they are `Arc` (stage 4). |
| `final class C: Sendable` with only `let`s of Sendable types | `Arc<C>`, plain fields, `alloc_sendable` (`classes.md` §17) | Swift's own rule. Otherwise Swift says "stored property 'x' of 'Sendable'-conforming class 'C' is mutable". |
| `class C: @unchecked Sendable` with `var`s | `Arc<C>`, each `var` a `SyncField<T>`, in both modes (stage 6) | `SyncField` is `Field` over a `RwLock`: `try_read`/`try_write` and Swift's exclusivity trap when it is held, so a race traps as an overlapping access does today, and concurrent reads are allowed. Swift trusts the programmer here; without `unsafe` we cannot, so we check. A `nonisolated(unsafe) var` of a `final class C: Sendable` is a `SyncField` too. |
| `actor A` | `Arc<A>`, `SyncField`s, plus an `ActorQueue` (§5) | The queue gives one job at a time, so the `try_lock` never fails, and costs one uncontended atomic operation. |
| Other classes | `Rc<C>`, unchanged | `!Send`: such a value stays on its thread. |
| `@Sendable` function type | `Arc<dyn Fn(..) + Send + Sync>`; a parameter or result is `impl Fn(..) + Send + Sync`. By default, `SwiftSendable` in place of `Send + Sync` (stage 2); in threaded mode both (stage 4) | Non-Sendable function types stay `Rc<dyn Fn>`. |
| `@Sendable` `async` function type | `Arc<dyn Fn(..) -> SendAsyncFnFuture + Send + Sync>`, with `SendAsyncFnFuture = Pin<Box<dyn Future + Send>>` (not yet) | The non-Sendable form (PR #556) stays as it is. A `@Sendable` async type is still lowered as the non-Sendable one (§8, stages 2 to 4). |
| Global `var` | a cell of a `static` (not thread-local) behind the global actor it is isolated to | Swift 6 requires a global `var` to be isolated to a global actor or `nonisolated(unsafe)`: "var 'counter' is not concurrency-safe because it is nonisolated global shared mutable state". `lower/isolation.rs` already knows each global's actor. `nonisolated(unsafe) var` is exempt from that check; its cell is the one every global of a Sendable type has in threaded mode, which traps on overlap (stage 6). |
| `AsyncStream.Continuation` | `Sendable` in Swift, so `Arc<Mutex<StreamState>>` in threaded mode | The element type must be `Sendable` for the continuation to cross threads; rustc checks that through `T: Send`. Done (stage 4 leftovers), except for `AsyncThrowingStream`, whose stored `any Error` is `Rc`. |

Two representations of a class depending on the mode would double the class lowering. The plan
avoids that. `Arc` is chosen by the declaration (`Sendable`, `@unchecked Sendable`, `actor`) in
both modes, so the single-threaded mode runs the same code for those types. Only the executor,
the actor queue and the globals' storage depend on the mode.

## 4. Region isolation: the gap

Swift 6 accepts this, because `b` is never used again after the task takes it:

```swift
final class Box { var n = 0 }
func f() {
    let b = Box()
    Task.detached { b.n += 1 }
}
```

It rejects the same task when `b` is used afterwards, or when `b` is a parameter:
- "sending value of non-Sendable type '() async -> ()' risks causing data races";
- "passing closure as a 'sending' parameter risks causing data races between code in the
  current isolation context and concurrent execution of the closure".

(These come from a SIL pass: `swiftc -typecheck` does not report them, while `-emit-sil` and a
full build do.)

Rust has no notion of a value that is `!Send` in general but sendable once it is disconnected:
`Rc<Box>` is never `Send`. Requiring `Send` on every spawn would reject `f` above, and much
ordinary Swift 6 code with it. The design does not ask for that:
- **A task whose future is `Send` goes to the shared queue** and may run on any worker.
- **A task whose future is not `Send` stays on the worker that spawned it**, in that worker's
  local queue, as `tokio::task::spawn_local` does. It is still concurrent with the other tasks,
  but not parallel to its spawner's thread. The program then runs as it does today.

The choice is made per spawn site, at compile time, without `unsafe` and without
specialization. Generated code calls `(&&SpawnProbe(fut)).spawn()`:
- `impl<F: Future + Send> Spawn for &SpawnProbe<F>` sends the task to the shared queue;
- `impl<F: Future> Spawn for &&SpawnProbe<F>` sends it to the local queue.

Method resolution picks the first impl whose bound holds ("autoref specialization"). This works
at concrete types, which every `Task { }` the compiler emits has. Inside a generic function it
falls back to the local queue, which is safe.

*As implemented (stage 3):* the probe is not emitted at the spawn site. Autoref specialization
does not work there: whether an `async` block is `Send` depends on the types it captures and
holds across `await`s, which rustc only knows once the body that defines it is type-checked, so
method resolution in that same body picks the `Send` impl and then fails with "future cannot be
sent between threads safely". The runtime makes the choice instead, by specialization
(`impl<F: Future> Place for F` with a `default fn`, and a `F: Future + Send` impl), which rustc
resolves at monomorphization, where the type is complete. The generated code does not change
(`Task::spawn(fut)`), and generic code gets the right queue too. The runtime already uses the
`specialization` feature elsewhere. Its known unsoundness concerns lifetimes, which do not apply
to a `Send` bound on a `'static` future.

The check Swift does is still wanted, since a program that passes here can be rejected by
swiftc. It would be a later pass over `lower/`'s data: a captured non-Sendable binding that is
used after the spawn. That pass is stage 7, and it is optional: without it, the difference is
only that such a program runs that one task on fewer threads.

*As implemented (stage 7):* `lower/region.rs`. The lowering records each `Task { }`,
`Task.detached { }` and `group.addTask { }` with what it knows there (the isolation of the
code, the types of the locals in scope, the closure's type); after lowering, a pass follows each
body that starts one, in evaluation order, with SE-0414's regions where the syntax shows them.
It reports swiftc's two errors with swiftc's positions and notes; the tests were checked
against swiftc 6.4.4. They are Swift 6's errors, so they need `-swift-version 6` (or
`-language-mode 6`). With `--threads` or `-strict-concurrency=complete` they are warnings with
"; this is an error in the Swift 6 language mode", as swiftc's Swift 5 mode reports them: such a
task still compiles, and runs on its worker as described above. Without either flag nothing is
reported, as swiftc's default Swift 5 mode reports nothing; the conformance programs are
written for that mode (program 255 changes a class object from tasks while its creator still
uses it).

## 5. The executor

### 5.1 Tasks

- **Workers.** `N = available_parallelism()` threads, or `--threads N`. The thread that calls
  `block_on` is worker 0 and the main thread.
- **Queues.**
  - Each worker has a local queue (`!Send` tasks, §4).
  - One shared injector queue (`Mutex<VecDeque<TaskId>>`, then a lock-free deque if it shows
    in profiles) holds `Send` tasks. An idle worker steals from it.
  - The main thread also drains the `MainActor` queue (§5.3).
- **Task table.** `Send` futures live in a sharded `Mutex<Slab<Slot>>`. Local futures stay in
  their worker's thread-local table, as all futures do today.
- **`TaskState`** becomes `Arc` with an `AtomicBool` for cancellation, `Mutex<Option<Waker>>`,
  and `Mutex<Vec<Arc<TaskState>>>` for children. `TaskWaker` is unchanged: it is already
  `Arc` + `AtomicBool`.
- **Timers.** One heap under a `Mutex`. The worker that finds no work sleeps until the next
  deadline, or until it is woken (a `Condvar`).
- **Task-locals.** `Rc<Binding>` becomes `Arc<Binding>`. The `Scoped` future already installs
  the task's bindings for the length of each poll, on whatever thread polls. So the cell has to
  be per worker: a `thread_local!` in the program crate, not a field of a shared globals
  struct.

### 5.2 Actors

An actor is a serial executor: one job at a time, and reentrant at suspension points. Without
custom executors, a queue per actor is enough:

```rust
pub struct ActorQueue { state: Mutex<QueueState> }     // owned by the actor's Arc storage
struct QueueState { busy: bool, waiting: VecDeque<Waker> }

/// Runs `body` isolated to the actor: it takes the actor's turn for each poll and gives it
/// back whenever `body` suspends, so other jobs can run on the actor while it waits.
pub fn isolated<F: Future>(q: &Arc<ActorQueue>, body: F) -> Isolated<F> { … }
```

- `Isolated::poll` takes the queue if it is free. If it is not, it registers its waker in
  `waiting` and returns `Pending`.
- It then polls `body`.
- On `Pending` and on `Ready` it releases the queue and wakes the first waiter.

This is Swift's model:
- between two suspension points an actor runs one job;
- at an `await` the actor is free, so `balance += await f()` behaves as it does today
  (DESIGN.md "Concurrency" §3).

**Where the compiler emits it.** The isolation pass (`lower/actor.rs`, `lower/isolation.rs`)
already finds every cross-actor access, the one place an `await` is required:
- **An `async` method of an actor** wraps its body in `isolated(&self.queue, async move { … })`.
- **A synchronous method called from outside** with `await` is lowered today by dropping the
  `await`. In threaded mode it becomes `isolated(&a.queue, async { a.m() }).await`.
- **Inside the actor** (`self`), nothing is emitted: the caller already holds the turn.

**`Field` borrows across `.await`.** The rule that no `Field` is borrowed across a suspension
point (DESIGN.md "Concurrency" §1) is what makes releasing the turn at `Pending` sound, so it
carries over unchanged.

*As implemented (stage 3, `task/mt.rs`):* the queues are as above, with a ticket on each entry
so that one worker keeps the single-threaded executor's FIFO order (§6). The `Send` futures live
in one `Mutex<HashMap>`, not a sharded slab: a poll takes a future out and puts it back, which
the profiles so far do not show. A task woken while a worker polls it is queued again after that
poll (a `running`/`notified` pair in its slot), so no wakeup is lost. Task-locals are installed
per poll as planned, but the cell stays a field of the program's `#[thread_local]` globals,
which is per worker already.

*As implemented (stage 4, `task/mt/actor.rs`, `lower/actor.rs`):*
- **The turn belongs to a task**, not to a future: `ActorQueue` records the task that holds it
  (the address of its `TaskState`) and its waiting tasks in FIFO order. A task that holds the
  turn takes it again without waiting, so an actor's method that calls another one of its own
  `async` methods, or `self`'s synchronous ones from a closure it runs in place, does not
  deadlock. No lock is held while a task is suspended.
- `isolated(actor, body)` takes the turn for each poll of `body` and gives it back after it, as
  above. `enter(actor).await` takes it until the returned guard drops.
- **An `async` method** (not `nonisolated`, not `static`) is `isolated(self, async move { body })`.
  So is an `async` function with an `isolated` parameter (`isolated(c.clone(), …)`).
- **An awaited synchronous access from outside** (`await c.value`, `await c.bump()`,
  `await c.items.count`, `await f(c)` where `f` takes `isolated Counter`) is
  `{ let a = &c; let _g = enter(a).await; <the access through a> }`.
- **Inside the actor**, nothing: the code holds the turn. A `Task { }` started in an actor's
  method is `Task::spawn(isolated(self, body))`: it waits for the method to suspend or end,
  as in Swift. A task body (`addTask`, `async let`, `Task.detached`) that reaches `self`
  enters like code outside.
- **The actor** is lowered as a Sendable class (`Arc`, `alloc_sendable`, `SendableSelfRef`)
  whose `var`s are `SyncField`s (a `RwLock` with `try_read`/`try_write` and Swift's exclusivity
  trap), plus an `__ts_queue: ActorQueue` field and `impl Actor`. So actors, and the tasks that
  capture them, are `Send + Sync`, and those tasks run on any worker. An actor with a superclass
  or subclasses (not valid Swift) keeps the default lowering.
- Without `--threads`, actors are lowered exactly as before (`Rc`, `Field`, no queue).

### 5.3 `MainActor` and global actors

*Stage 3 (interim):* every global actor, `MainActor` included, runs its code on the main thread.
The lowering wraps each awaited call or access that crosses into a global actor, and
`MainActor.run`'s body, in `{ let _g = hop_main().await; … }`: the task's wakes go to the main
thread's queue while it holds the guard, as `isolated_main` below does for the main actor alone.
A non-`Send` task on another worker cannot move and runs the code where it is. `Task { }` that
inherits an isolation (top-level code, global-actor code, an actor's method) is
`Task::spawn_local`. Global variables stay in the main thread's thread-local cells, which trap
on another thread; a lazy `let` of a `Send + Sync` type (`Global::lazy_let`) and a task-local's
default can be read on any worker. Stage 4 replaces this with the queues below.

*Stage 4 (as implemented):*
- **Each global actor other than `MainActor` has its own queue**: `global_actor("G")`, a static
  `ActorQueue` per name, created on first use. Code isolated to `G` takes it as an actor's
  method takes its actor's: an `async` function or method is `isolated(global_actor("G"), …)`,
  an awaited synchronous call or access from outside is `{ let _g = enter(global_actor("G")).await; … }`,
  and a `Task { }` started in `@G` code is `Task::spawn(isolated(global_actor("G"), …))`.
  Code isolated to `G` runs on any worker, so two global actors run in parallel.
- **`MainActor`** keeps the stage 3 hop: `hop_main` moves the task to the main thread, whose
  queue is the main actor's. A `Task { }` in main-actor code is `Task::spawn_local` on it.
- **Global variables** live in one plain `static` per crate (not thread-local). A cell of a
  `Send + Sync` type is shared: a `RwLock` that traps on an overlapping access. Its accesses
  are made by code holding its global actor's turn (the isolation pass checks that), so the lock
  is never contended. A cell of a non-`Send` type is kept by the thread that initialized it
  (the main thread), and traps on another one. Task-locals keep their own `#[thread_local]`
  cell.
- **A `@globalActor actor G`'s own instances** use `global_actor("G")` as their queue (their
  `impl Actor`), so `G.shared`'s methods and `@G` code run on one executor, as in Swift (stage 4
  leftovers). Another instance of `G` (Swift lets a program make one, though global actors
  usually have a `private init()`) shares that queue too: more serial than Swift, never less.
  `static let shared = G()` is a lazy global cell, made once (before, a `static let` of a class
  was evaluated at each access, so every `G.shared` was a new instance).
- **`async` closures isolated to a global actor** (`{ @G in … }`, `Task { @G in … }`, a closure
  for a `@G () async -> T`, also a `@Sendable` one) run their body in
  `isolated(global_actor("G"), async { … })`, or after `hop_main` for `@MainActor`
  (`isolate_async_closure`). A `Task { @G in }` does not also take its context's queue.

- **A global actor** is an actor whose queue is a static: `G.shared`'s `ActorQueue`. Code
  isolated to it is wrapped like an actor's.
- **`MainActor`** is the same, except that its jobs must run on the main thread.
  - `isolated_main(body)` checks the thread. Off the main thread, it moves the task to the main
    thread's queue (re-registering its waker there) and returns `Pending`. That move is Swift's
    hop to the main actor.
  - `MainActor.run { }` is `isolated_main` around its closure.
  - Top-level code that awaits is already on the main actor (SE-0343, `lower/isolation.rs`).
- **Global `var`s isolated to a global actor** are only reached while holding that actor's turn
  (the isolation pass guarantees it). So their cells can be `Mutex`es that are never contended.

### 5.4 Output

`print` takes the stdout lock for the whole line, as Swift's does, so lines never interleave
within each other. Their order across tasks is up to the scheduler, as in Swift.

## 6. Determinism and testing

With more than one worker, the interleaving depends on the machine, as Swift's does. That is
why the threaded mode is opt-in, and why every existing suite (run, fail, conformance, apps,
docs) stays on the default executor.

The threaded mode gets its own tests:
- **Order-independent programs.** They sort their output, or join every task before printing.
  They run at `--threads 1`, `2` and `4`, and every run must print the same.
- **A stress test** for each primitive: an actor counter under 10,000 concurrent increments, a
  task group fan-out, and stream producers on several threads.
- **Fail tests** for each Sendable error the mode adds (§3, §4).

`--threads 1` runs the threaded runtime on one worker. It keeps the default executor's FIFO
order, so the existing suites can also run against the new runtime. That is a cheap and broad
check of its single-thread behaviour.

## 7. Cost

### 7.1 Measured

Measured on the development machine (4 vCPUs), rustc `-O`, uncontended, 10⁸ iterations per
row:

| Operation | ns per operation |
|---|---|
| `Rc` clone + drop | 0.98 |
| `Arc` clone + drop | 15.0 |
| `RefCell::borrow_mut`, increment | 0.48 |
| `Mutex::lock`, increment | 13.7 |
| `AtomicI64` relaxed load + store | 0.48 |

### 7.2 Consequences

- **Classes stay `Rc` unless they are Sendable.** A retain/release is about 15× slower as
  `Arc`. Class-heavy code (the `binarytrees` benchmark) would pay
  that on every retain and release if every class were `Arc` (not measured end to end). Only Sendable classes and actors pay, as in Swift,
  where non-Sendable classes are also confined to one isolation domain.
- **Actor state** is behind a lock taken once per isolated section, not per access. A property
  access inside the actor then costs about what `Field` costs today. Entering an actor from
  outside costs about 30 ns (lock plus unlock) more than today, against Swift's hop through
  its executor.
- **Task-local reads** go through `Arc` instead of `Rc`: one atomic per bind, none per read.
- **Default mode: nothing.** The threaded runtime is a separate module (`task::mt`) behind a
  Cargo feature of `rustyswift-rt`, built into its own runtime directory key, as `core-<key>`
  is. The default build does not compile it. The benchmark opcode check
  (`stdlib-in-rustyswift.md` §2) applies to every stage: new non-generic runtime code, even an
  unused `static`, changes the generated code of every benchmark, which is why the code must
  sit behind the feature.

## 8. Staged plan

Each stage is one PR with run, fail and conformance tests. Stages 1 and 2 are useful without
threads.

1. **Sendable classes as `Arc`** (`classes.md` §17). *Done* (`lower/sendable.rs`). A
   `final class C: Sendable` with only `let`s of Sendable types becomes `Arc<C>`, built with
   `alloc_sendable`.
   - Swift's errors for the rest: "stored property 'x' of 'Sendable'-conforming class 'C' is
     mutable", "non-final class 'C' cannot conform to the 'Sendable' protocol", "class 'C'
     cannot conform to the 'Sendable' protocol" (a non-Sendable superclass), and "stored
     property 'x' … has non-Sendable type 'K'".
   - `T: Sendable` becomes `T: SwiftSendable`, an auto trait of the runtime
     (`rustyswift_rt::sendable`). It stands in for `Send + Sync` until actors and the runtime's
     handles are `Send` (stages 3 and 4).
     - A struct or enum of Sendable values satisfies it, as Swift infers `Sendable` for it; a
       `public` one does too, which Swift does not infer (§3).
     - Classes do not, except Sendable classes: every class stores a `SelfRef`, which is
       `!SwiftSendable`.
     - Actors do: each one gets an `impl SwiftSendable`, emitted for a `public` actor and in a
       program that mentions `Sendable`, so that other programs lower as before. So do task
       handles and continuations.
     - rustc's error is in Swift's words: "type 'C' does not conform to the 'Sendable'
       protocol".
   - Existing programs keep `Rc`, and lower byte for byte as before
     (`tests/lowering/same_as_base.sh`). The exception is a program whose non-final class
     declares `Sendable`: Swift 6 rejects it, and so does RustySwift now (Swift 5 warns).
   - `weak`/`unowned` references to a Sendable class (properties, locals, capture lists, and an
     `unowned let` in a Sendable class) are `WeakRef<C, Arc<C>>` / `Unowned<C, Arc<C>>`: the
     runtime's weak and unowned references take the strong reference type as a second
     parameter (`RefPtr`: `Rc` by default, or `Arc`), so they are `Send + Sync` when `C` is.
     A class-constrained protocol that refines `Sendable` (`protocol P: AnyObject, Sendable`)
     has only Sendable classes, so its `any P` is `Arc<dyn P>`: Sendable classes conform
     (`impl P for Arc<__T>`), convert to it, are held weakly through it, and come back with
     `as?`/`is`/`as!` (`ts_downcast_arc`). Tests: conformance program 273,
     `tests/threads/sendable_weak_refs.swift`.
   - Where an `Rc` of a class object is expected (`AnyObject`, an `any P` of a class-constrained
     protocol that does not refine `Sendable`, a thrown error's `ClassError`), a Sendable object
     is wrapped: `ts_share(obj)` is an `Rc<SharedObject<C>>`, which holds the `Arc`. The wrapper
     is the object for everything Swift observes: `===` and `ObjectIdentifier` compare the
     `Arc`'s address (`ClassObject::ts_addr`), it prints as the object, `as?`/`is`/`catch let e
     as C` find it (`ts_downcast_shared`), conformances forward through
     `impl P for SharedObject<__T>`, and a `weak`/`unowned` `AnyObject` (or `any P`) follows the
     `Arc`, not the wrapper: its weak pointer (`RcWeak::Shared`) keeps a `sync::Weak` and makes a
     new wrapper when read. Tests: conformance program 277,
     `tests/threads/sendable_class_objects.swift`. Actors stay `Rc` (stage 4), but are
     `SwiftSendable`.
   - Tests: `tests/run/sendable_classes.swift`, `tests/run/sendable_actors.swift`,
     `tests/fail/sendable_class_*.swift`, `tests/fail/sendable_constraint.swift`,
     conformance program 253.
2. **`@Sendable` closure types as `Arc`**. *Done* for synchronous ones (`lower/sendable.rs`,
   `is_send_fn`). Non-Sendable function types stay `Rc`.
   - A stored `@Sendable (A) -> R` is `Arc<dyn Fn(A) -> R + SwiftSendable>`; a parameter or
     result is `impl Fn(A) -> R + SwiftSendable`. `SwiftSendable` (stage 1) becomes
     `Send + Sync` once actors are `Send` (stage 4). It is `Fn`, not `FnMut`, so mutating a
     captured variable is an error, as in Swift. Capturing a non-Sendable value (a plain class,
     a non-Sendable closure) is "type 'C' does not conform to the 'Sendable' protocol";
     capturing an actor is fine.
   - `ts_send_fn<N>` stores a returned or `@escaping` one; `ts_unsend_fn<N>` wraps a stored one
     where a plain closure is expected (Swift converts implicitly). A struct or Sendable class
     that stores one is Sendable.
   - Deferred (see stages 3 and 4): `@Sendable` *async* function types (`SendAsyncFnFuture`). Their
     futures await the runtime's (`Task.sleep`, task handles, actor calls), which are not `Send`
     until the threaded runtime exists (conformance program 215 awaits `Task.sleep`). So a
     `@Sendable` async type lowers exactly as a non-Sendable one, and a Sendable class cannot
     store one yet (an error that says so).
   - `Task {}` / `Task.detached {}` closures do not change: their `Send` bound belongs to the
     spawn probe of §4 (stage 3). Programs that do not write `@Sendable` lower byte for byte as
     before, and the benchmarks' code is unchanged.
   - Tests: `tests/run/sendable_closures.swift`, `tests/fail/sendable_closure_*.swift`,
     conformance program 258.
3. **The threaded executor**, `task::mt` behind a feature, with `--threads N` /
   `[async] threads = N`. *Done* (`rustyswift-rt/src/task/mt.rs`, DESIGN.md "Concurrency"
   §2.3.1).
   - Covers tasks, groups, `async let`, timers, cancellation, task-locals as `Arc`, and the
     spawn probe of §4.
   - The runtime is built twice (`rustyswiftc/build.rs`): the default one, and `mt/` with the
     `mt` feature; `--threads N` links the second and its own core (`core-mt-<key>`). The
     single-threaded executor moved verbatim to `task/st.rs`; the 12 benchmarks keep their
     opcodes, and programs without `--threads` lower byte for byte as before.
   - Lowering in threaded mode: `block_on_threads(N, main)`; `Task::spawn_local` for a
     `Task { }` that inherits an isolation; `hop_main` around global-actor code (§5.3, interim);
     `Global::lazy_let` for lazy `let` cells, and a task-local's default read through its
     initializer.
   - Deviations: the probe of §4 is specialization in the runtime, not autoref specialization at
     the spawn site (§4). Actors stay on their creator's thread (they are `Rc`, so a task that
     holds one is not `Send`); global actors share the main thread (§5.3). A task-local value
     must be `Send + Sync`. A trap on a worker ends the process with status 101.
   - Not in this stage: `@Sendable` async function types (`SendAsyncFnFuture`). On the default
     executor the runtime's futures (`Task.sleep`, task handles, streams) are not `Send`, so a
     `@Sendable` async closure that awaits them could not be `Send` there; making its type
     depend on the mode would split the closure lowering. Stage 4 made actors and their calls
     `Send`, but left these types as they are (see stage 4).
   - Tests: `tests/threads/run.sh` (in CI) compiles the order-independent programs of
     `tests/threads/` (reductions, a cancellation stress test, a group stress test, a non-Sendable
     capture, an actor counter, task-locals, timers, `Task { }` on the main actor, global-actor
     hops) with `--threads 1`, `2` and `4` and without `--threads`, runs each binary several
     times, and compares the output; and it runs every async program of `tests/run` and the
     conformance corpus with `--threads 1`, whose output must be the default executor's exactly.
     The runtime's own tests run with `cargo test -p rustyswift-rt --features mt`.
4. **Actors and global actors on the threaded executor**: `ActorQueue`, `isolated`, the
   `MainActor` main-thread queue, `SyncField`, and global `var`s behind their actor. *Done*
   (`rustyswift-rt/src/task/mt/actor.rs`, `sync_field.rs`, `global/mt.rs`; `lower/actor.rs`;
   §5.2 and §5.3 "as implemented").
   - Runtime: `ActorQueue`, `Actor`, `isolated`, `enter`, `global_actor`; `SyncField<T>`; the
     threaded `Global<T>` (shared `RwLock` cells for `Send + Sync` values, per-thread
     otherwise).
   - Lowering, in threaded mode only: actors as Sendable classes with `SyncField`s and a queue;
     `async` actor methods and global-actor functions wrapped in `isolated`; awaited synchronous
     cross-actor accesses wrapped in `enter`; `Task { }` in actor or global-actor code on that
     actor's queue; one queue per global actor; globals in a shared static; `Sendable`
     constraints and `@Sendable` closure types get `Send + Sync` (`thread_safe_bounds`,
     `ts_send_fn<N>`).
   - `isolated` parameters (SE-0313), in both modes: `func f(_ c: isolated Counter)` reaches
     `c`'s state without `await`; a call from outside awaits, and in threaded mode takes `c`'s
     turn (a synchronous `f`) or `f`'s body does (an `async` one). A non-actor type is
     "'isolated' parameter type 'T' does not conform to 'Actor' or 'DistributedActor'".
   - Deviations and gaps:
     - A global or static `var` of a non-`Send` type stays on the thread that initialized it
       (the main thread), and traps when used on another one.
     - *Done since:* in threaded mode an `AsyncStream`'s state and a checked continuation's slot
       are `Arc<SyncCell>` (a `Mutex` with `RefCell`'s `borrow_mut`), so a stream of `Send`
       elements, its continuation, its iterator and a non-throwing checked continuation are
       `Send + Sync`: a task that holds one moves between workers, and a `@Sendable` closure
       can capture a continuation, as in Swift. An `onTermination` handler must then be `Send`
       (Swift's is `@Sendable`). *Deviation:* an `AsyncThrowingStream` keeps `Rc` state, since
       the error it stores is an `any Error`, which is `Rc` here; its continuation is the
       separate type `ThrowingContinuation` in threaded mode (the lowering names it,
       `stream_rust_ty`), and a throwing checked continuation is not `Send` either. The
       default build keeps one `Continuation` over `Rc<RefCell>`, generated by the same macro
       (`stream_core!`), so its code is unchanged. Tests: `tests/threads/stream_producers.swift`,
       the runtime's `streams_are_send_in_threaded_mode`.
     - `@Sendable` async function types (`SendAsyncFnFuture`) are still lowered as the
       non-Sendable ones, so a task that holds a stored one stays on its worker. Now that the
       runtime's futures are `Send` (streams included), what is left is the lowering, and one
       rule that has no Rust equivalent: a `Send` future cannot hold a non-Sendable value across
       an `await`, which Swift allows inside a `@Sendable` closure (the value is local to it).
       Requiring it would reject valid Swift programs, so this stays a deviation until region
       isolation (stage 7) can tell those programs apart.
     - *Done since (stage 4 leftovers):* a `@globalActor actor G`'s methods run on `@G` code's
       queue; `{ @G in … }` closures and `@G` async function values run on `G`'s queue (§5.3).
       Code inside an actor's declaration that is not isolated to it reaches `self`'s state as
       from outside, in both modes, with swiftc's errors: a `nonisolated` method, a `@Sendable`
       closure ("actor-isolated property 'count' can not be referenced from a Sendable
       closure"), a `Task.detached`/`addTask` body; `async let x = self.count` awaits the read,
       which in threaded mode takes the turn. A plain closure stays isolated, as in Swift (it
       is not `Send`, so it cannot leave its worker; a call of it while another task holds the
       turn would trap in a `SyncField`). Tests: `tests/threads/global_actor_closures.swift`,
       `tests/fail/actor_self_nonisolated.swift`, conformance program 268.
     - `weak`/`unowned` references to an actor are `Arc`-backed in threaded mode, as for a
       Sendable class (stage 1), and so is an actor as `AnyObject` there.
   - The default mode is unchanged: programs built without `--threads` lower byte for byte as
     before (`tests/lowering/same_as_base.sh`), and the 12 benchmarks keep their opcodes.
   - Tests: `tests/threads/` (actor bank transfers, reentrancy, actors made on one worker and
     called from others, a global-actor test with one queue per actor, main-actor UI-like
     updates, an actor stress test, `isolated` parameters), the runtime's `task::mt::tests::actors`,
     `sync_field` and `global::mt` tests, `tests/fail/isolated_parameters.swift`, and conformance
     program 263.
5. **Diagnostics.** The rewriter turns rustc's "`Rc<C>` cannot be sent between threads safely"
   and "future cannot be sent between threads safely" (where a `Send` bound is required:
   `@Sendable` closures, Sendable stored properties) into Swift's wording. Also "var 'x' is not
   concurrency-safe because it is nonisolated global shared mutable state", in threaded mode.
   *Done* (`diagnostics/mod.rs`, `lower/sendable.rs`, `lower/isolation.rs`):
   - rustc's "`X` cannot be sent/shared between threads safely" whose note names a captured
     variable ("required because `c` is used within this closure") becomes "capture of 'c' with
     non-Sendable type 'C' in a '@Sendable' closure" at the use, in both modes. Duplicates at
     one span (rustc reports `Send` and `Sync` separately) are dropped, and the closing "aborting
     due to N previous errors" counts what is shown.
   - rustc's "cannot assign to `x`, as it is a captured variable in a `Fn` closure" (and the
     "cannot borrow as mutable" form) becomes "mutation of captured var 'x' in
     concurrently-executing code", as swiftc says for a `@Sendable` closure.
   - An `async` `@Sendable` closure is not `Send` (stage 2 gap), so rustc says nothing about it;
     the lowering checks its captures itself (`check_sendable_async_captures`): an outer local
     whose type is not Sendable is the same "capture of …" error.
   - In threaded mode, a `static var`, or a global `var` outside the main file, that is not
     isolated to a global actor, not `@TaskLocal` and not `nonisolated` is "static property 'x'
     is not concurrency-safe because it is nonisolated global shared mutable state" (or "var
     'x' …"), with swiftc's notes. Main-file globals are exempt: swiftc treats them as
     `@MainActor`, and the runtime keeps them on the main thread (stage 3).
   - Deviation: "future cannot be sent between threads safely" has no case to rewrite. Nothing
     the lowering emits requires a `Send` future: a task whose future is not `Send` runs on its
     worker (§4) instead of being rejected. Its wording is left as rustc's.
   - Tests: `tests/fail/sendable_closure_captures.swift`,
     `sendable_async_closure_captures.swift`, `sendable_closure_mutation.swift`,
     `shared_async_closure_mutation.swift`, `threads_sendable_bounds.swift`,
     `threads_global_state.swift`; each was checked against swiftc 6.4.4 in Swift 6 mode.
6. **`@unchecked Sendable` classes and `nonisolated(unsafe)`**, as trapping `Mutex` cells.
   *Done* (parser: `Modifiers::unchecked_sendable` and `nonisolated_unsafe`; `lower/sendable.rs`):
   - `class C: @unchecked Sendable` (or `extension C: @unchecked Sendable`) without a superclass
     or subclasses is an `Arc` in both modes, like a Sendable class, and its `var`s are
     `SyncField`s (now built without the `mt` feature too). The compiler emits
     `impl SwiftSendable for C`, since Swift takes the programmer's word. `SyncField` uses a
     `RwLock` that is only tried, not `Mutex`: several threads may read at once, and an access
     that overlaps a modification traps with Swift's exclusivity message.
   - `nonisolated(unsafe) var` in a `final class C: Sendable` is allowed and is a `SyncField`.
     A `nonisolated(unsafe)` global or `static var` is exempt from stage 5's
     global-shared-state error. Plain `nonisolated` is not exempt, as in swiftc. In an actor, a
     `nonisolated(unsafe) var` is reached without `await`; in threaded mode it is a `SyncField`
     like the actor's other `var`s.
   - Deviations, each reported as "not supported yet":
     - an `@unchecked Sendable` class with a superclass or subclasses (its objects are `Rc`s);
     - one with `weak` or `unowned` properties;
     - with `--threads`, one that stores a non-Sendable value (an `Rc` cannot cross threads;
       swiftc accepts it) or has a `lazy var` (its storage is a `OnceCell`).
   - Also a deviation: a `nonisolated(unsafe)` local is parsed, but a `@Sendable` closure still
     cannot mutate it.
   - Single-threaded programs that use neither feature lower exactly as before.
   - Tests:
     - `tests/run/unchecked_sendable.swift`
     - `tests/run/unchecked_sendable_exclusivity.swift` (the trap)
     - `tests/threads/unchecked_sendable.swift`
     - `tests/fail/unchecked_sendable_unsupported.swift`
     - `tests/fail/threads_unchecked_sendable.swift`
     - conformance program 269
7. **Optional.**
   - Region isolation's "sending … risks causing data races" checks (§4), so threaded mode
     rejects what swiftc rejects. *Done* for the common cases (`lower/region.rs`; §4 "as
     implemented"):
     - Modes: errors with `-swift-version 6` / `-language-mode 6`; warnings ending "; this is an
       error in the Swift 6 language mode" with `--threads` or `-strict-concurrency=complete`;
       nothing otherwise (swiftc's Swift 5 mode).
     - A spawn's closure that captures a non-Sendable parameter, a value the enclosing closure
       captured (`group.addTask { shared.n += 1 }` in a task group's body), or a non-Sendable
       `self`: "passing closure as a 'sending' parameter risks causing data races between code
       in the current isolation context and concurrent execution of the closure", with "closure
       captures 'c' which is accessible to code in the current isolation context" at the first
       use in the closure. In code isolated to the main actor, a global actor or an actor, the
       wording is swiftc's ("main actor-isolated code", "global actor 'G'-isolated code",
       "'self'-isolated code").
     - A spawn's closure that captures a non-Sendable local (directly, or through a value made
       from it: a struct that stores it, a closure that captures it, an element of an array)
       which the code that started the task uses afterwards, on any path (a later iteration of
       a loop included): "sending value of non-Sendable type '() async -> ()' risks causing data
       races", with "Passing value of non-Sendable type '() async -> ()' as a 'sending' argument
       to initializer 'init(name:priority:operation:)' risks causing races in between local and
       caller code" at the spawn (`static method 'detached(name:priority:operation:)'`,
       `instance method 'addTask(priority:operation:)'`) and "access can happen concurrently" at
       the first use after it.
     - Not reported: `Task { }` in code isolated to a global actor, or in an actor's code when
       its closure uses `self` (it runs on that actor); captures of Sendable values (numbers,
       strings, structs of them, Sendable and `@unchecked Sendable` classes, actors, classes
       isolated to a global actor, `@Sendable` closures, task handles); `_ = c`.
     - Positions follow swiftc's SIL locations: a method call at the method's name, a property
       read at the property, a plain argument at the callee (at the argument for `print`),
       `x = v` at the `=`, `x.n += v` and a mutating method through a property at the root, a
       closure at its `{`, a tuple at its `(`, `c?.f()` at the `?`, a `defer` at `defer`, and a
       loop's next iteration at the spawn.
     - A call that sends a non-Sendable argument: to an actor's method or initializer, to a
       function, method or initializer isolated to a global actor (from code not isolated to
       it), to a nonisolated `async` (`@concurrent`) function from isolated code, or for a
       `sending` parameter (SE-0430). The argument (a local, a stored property of one or of
       `self`, an element) is sent: a later use of its region is "sending 'b' risks causing data
       races" at the callee, with "sending 'b' to actor-isolated instance method 'keep' risks
       causing data races between actor-isolated and local nonisolated uses" ("'b' used after
       being passed as a 'sending' parameter; Later uses could race") and "access can happen
       concurrently". Each argument is a send of its own. A value the calling code's isolation
       holds (a parameter, an actor's state, a value made from one) is reported at once, in
       swiftc's words for that isolation ("between actor-isolated code and code in the current
       isolation context", "sending main actor-isolated 'p' to …", "'p' is passed as a
       'sending' parameter; Uses in callee may race with …"). For a `@concurrent` callee only
       such a value is reported, as swiftc does.
     - `async let x = e`: the values `e` uses are sent into the child until `x` is read; a use
       before that is "sending 'b' risks causing data races" at `e`, with "sending 'b' into
       async let risks causing data races between async let uses and local uses". A value the
       calling code holds is reported at its use in `e`.
     - A `sending` parameter is a value nothing else holds, like a local: a task may take it
       when nothing uses it afterwards.
     - Top-level code: swiftc checks the closures in it (a `Task { }`, a task group's body),
       which run on the main actor and in which top-level variables are main-actor-isolated
       values; not the top-level statements themselves. RustySwift does the same.
     - The receiver of an instance method is sent with its arguments, after them: a
       `@concurrent` method or protocol requirement called from isolated code ("sending main
       actor-isolated 'p' to @concurrent instance method 'load()' …"), a global actor's method
       on a value that is not Sendable. A class-bound existential receiver (`any Q`) is the
       value it opens ("sending value of non-Sendable type 'any Q' …", "… risks causing races in
       between main actor-isolated and @concurrent uses"). A protocol requirement takes its
       protocol's global actor (`@MainActor protocol P`). A closure value called runs with its
       type's isolation ("sending 'b' to main actor-isolated callee …", "… to @concurrent
       callee …"); a closure literal that isolated code passes to a `@concurrent` function, and
       a local closure isolated code makes, are that code's. Code in a detached task's closure,
       a task group child's and a `@Sendable` closure is nonisolated.
     - `Task { @MainActor in … }` (or another global actor; `Task.detached`, `addTask`): each
       value the closure captures is sent to that actor on its own, reported at its first use
       in the closure ("'b' is captured by a main actor-isolated closure. main actor-isolated
       uses in closure may race against later nonisolated uses"; "global actor 'G'-isolated
       'p' is captured by …" for a value the calling code holds; a capture list's copy is a
       "value of non-Sendable type 'Box'", and one of a held value is "task or actor-isolated
       value cannot be sent"). Code already isolated to that actor sends nothing.
     - A nested function uses what it captures (through the nested functions it calls too)
       where it is called or used as a value, at that position: a task's closure that calls it
       captures those values (reported where the nested function uses them, as a capture of a
       "nonisolated closure" for a global-actor task), and a call merges them with its
       arguments and result. A captured tuple or non-class existential is reported as
       "accessible to" the calling code, as swiftc does for a value a closure copies.
     - Deviations (no error where swiftc reports one): a task body whose result type the
       lowering does not know. With `--threads` or `-strict-concurrency=complete` (Swift 5
       mode), swiftc also warns about `Task.detached { @MainActor in … }` started from the main
       actor; RustySwift does not. When one function has several errors, swiftc's order among
       them is not always source order; RustySwift's is, except that the sends of one call and
       the captures of one global-actor closure are reported in their order.
     - Tests: `tests/fail/region_isolation_sent.swift`, `region_isolation_captured.swift`,
       `region_isolation_sends.swift`, `region_isolation_sending.swift`,
       `region_isolation_top_level.swift`, `region_isolation_global_actor_closures.swift`,
       `region_isolation_local_functions.swift`, `region_isolation_callees.swift`,
       `tests/run/region_isolation_warnings.swift`, `tests/threads/region_isolation.swift`,
       `region_isolation_sends.swift` and `region_isolation_callees.swift` (built with
       `-swift-version 6`; `tests/threads/run.sh` passes a test's `// flags:`). With
       `-swift-version 6`, every program of `tests/run`, `tests/threads`, `tests/apps` and the
       conformance corpus that awaits, starts a task or declares an actor gets exactly swiftc
       6.4.4's region-isolation errors (positions and notes included).
     - A task group's child type must be Sendable: `withTaskGroup(of: (Int, R).self)` with an
       unconstrained `R` is "type 'R' does not conform to the 'Sendable' protocol" (a warning
       with `-strict-concurrency=complete`) at `withTaskGroup` (and at its body, for a concrete
       type such as a class), at each use of the group and twice at a `for await` over it, as
       swiftc reports it (`sendable.rs`, `check_group_child`; conformance program 214,
       `tests/fail/task_group_child_not_sendable.swift`). swiftc stops at these errors before
       region isolation; RustySwift does too (`check_regions` runs only on a program without
       errors).
   - A tokio multi-thread backend (DESIGN.md "Concurrency" §2.4).

Stages 1 and 2 are a few hundred lines each in `lower/`. Stage 3 is the bulk: the runtime's
`task/` doubles in size. Stage 4 rides on the isolation passes that exist.

## 9. Open questions

- **Should threaded mode require Swift 6's strict rules everywhere?** The plan only rejects
  what would be unsound in Rust, and keeps non-`Send` tasks local (§4). Swift 6 rejects more
  (stage 7): threaded mode warns about it, and `-swift-version 6` rejects it.
- **`deinit` order.** The last `Arc` release may run on any worker, so a `deinit`'s `print`
  can move. Swift has the same behaviour; tests must not depend on it.
- **Libraries.** A library and its clients must agree on the mode, since a Sendable class or an
  actor's representation must match. The runtime key already separates the builds. The interface
  file should record the mode, and the driver should report a mismatch.
- **Isolated `deinit`** (SE-0371) and **`nonisolated(nonsending)`** (SE-0461; the default for
  `async` functions in Swift 6.2 and later under the approachable-concurrency settings). In the
  threaded mode, the second changes which executor a nonisolated `async` function runs on.
  Neither is needed for stage 4.
- **Work stealing between local queues** is impossible for `!Send` tasks. A worker that is
  stuck on a long synchronous job delays its local tasks. Swift's cooperative pool has the same
  property for every task.

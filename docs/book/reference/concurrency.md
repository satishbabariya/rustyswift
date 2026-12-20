# Concurrency

RustySwift has Swift's structured concurrency:
- `async`/`await`;
- `Task`, `async let`;
- task groups;
- cancellation and `Task.sleep`;
- actors;
- `AsyncSequence`, `AsyncStream` and continuations.

`async func` is a Rust `async fn`, and `await` is `.await`. By default a small executor in the
RustySwift runtime runs all tasks on the main thread, in a fixed order. Every run of a program
therefore prints the same output, though Swift itself makes no such promise. A program can opt
into running its tasks on several threads instead (`--threads N`, see
[Running tasks on several threads](#running-tasks-on-several-threads)). The design is described
in [docs/DESIGN.md](../../DESIGN.md), "Concurrency".

## `async` functions and `await`

An `async` function can suspend. Call it with `await`, from another `async` function or from
top-level code. `await` covers its whole operand, as in Swift: `await f() + g()` awaits both
calls.

```swift
func double(_ x: Int) async -> Int {
    x * 2
}

func sum(_ xs: [Int]) async -> Int {
    var total = 0
    for x in xs {
        total += await double(x)
    }
    return total
}

print(await double(21))
print(await double(1) + double(2))
print(await sum([1, 2, 3]))
```

```output
42
6
12
```

A program whose top-level code awaits, or that starts a task anywhere, runs on the executor.
An `@main` type's `static func main()` can be `async` and can throw:

```swift
@main
struct App {
    static func main() async {
        print(await greeting())
    }
    static func greeting() async -> String { "hello" }
}
```

```output
hello
```

`try` comes before `await`. The call is awaited first, then its error propagates
(`f().await?`). `try?`, `try!` and `do`/`catch` work as with synchronous calls.

```swift
enum NetError: Error { case refused }

func fetch(_ id: Int) async throws -> String {
    if id == 0 { throw NetError.refused }
    return "item\(id)"
}

print(try await fetch(1))
print((try? await fetch(0)) == nil)
do {
    _ = try await fetch(0)
} catch {
    print("caught \(error)")
}
```

```output
item1
true
caught refused
```

An `async` function can call itself, directly or through other functions and methods:

```swift
indirect enum Expr {
    case number(Int)
    case sum(Expr, Expr)
}

func evaluate(_ e: Expr) async -> Int {
    switch e {
    case .number(let n):
        return n
    case .sum(let a, let b):
        return await evaluate(a) + evaluate(b)
    }
}

func isEven(_ n: Int) async -> Bool { n == 0 ? true : await isOdd(n - 1) }
func isOdd(_ n: Int) async -> Bool { n == 0 ? false : await isEven(n - 1) }

print(await evaluate(.sum(.number(1), .sum(.number(2), .number(3)))))
print(await isEven(10))
```

```output
6
true
```

Each awaited call on such a cycle allocates its callee's state on the heap (`Box::pin`), since
an `async` function's state would otherwise have to contain itself. Calls that are not on a cycle
are unchanged.

The compiler rejects:
- an `async` call outside an `async` function: "'async' call in a function that does not support concurrency";
- an `async` call without `await`: "expression is 'async' but is not marked with 'await'";
- `await try` (write `try await`).

```swift,fail
func fetch() async -> Int { 1 }
func total() -> Int {
    return fetch() + 1
}
print(total())
```

```error
'async' call in a function that does not support concurrency
```

## Tasks

`Task { … }` starts a task. It runs when the current task next suspends, and `await t.value` waits
for its result. A body containing `try` makes a throwing task, and its value is read with
`try await`. `Task.detached { … }` is the same on one thread, except that it does not inherit
task-local values. A priority argument is accepted and ignored.

A task body owns what it captures, like any escaping closure. Write `copy x` inside it to give
the task its own copy and keep using `x` outside. Mutating a captured `var` is an error, as in
Swift 6: return the value from the task instead. A class object is a reference, so a task may
change the properties of one it captured (`counter.count += 1`), and the code that started the
task sees the change.

```swift
func square(_ n: Int) async -> Int {
    await Task.yield()
    return n * n
}

let names = ["a", "b"]
let t = Task {
    "\((copy names).count) names, \(await square(4))"
}
print("started")
print(await t.value)
print(names)
```

```output
started
2 names, 16
["a", "b"]
```

Cancellation is cooperative:
- `t.cancel()` sets a flag on the task and its children;
- the task checks the flag with `Task.isCancelled`, or with `try Task.checkCancellation()`, which throws `CancellationError`;
- `try await Task.sleep(nanoseconds:)` and `Task.sleep(for: .milliseconds(n))` throw at once when the task is cancelled;
- `await Task.yield()` lets every other ready task run first.

```swift
let sleeper = Task {
    do {
        try await Task.sleep(for: .seconds(60))
        return "woke up"
    } catch {
        return "cancelled: \(error)"
    }
}
await Task.yield()
sleeper.cancel()
print(await sleeper.value)
```

```output
cancelled: CancellationError()
```

## `async let`

`async let` starts a child task and keeps going. Each use of the name awaits the child's value.
A throwing initializer is read with `try await`.

```swift
func price(of item: String) async throws -> Int {
    await Task.yield()
    if item == "pear" { return 4 }
    return 3
}

func total() async throws -> Int {
    async let a = price(of: "apple")
    async let p = price(of: "pear")
    return try await a + p
}
print(try await total())
```

```output
7
```

An `async let` that is never awaited is cancelled when its scope ends. Swift also waits for it
at that point; RustySwift does not.

## Task groups

`withTaskGroup(of:)` and `withThrowingTaskGroup(of:)` run a dynamic number of children:
- `group.addTask { … }` starts one;
- `for await v in group`, or `while let v = await group.next()`, reads the results in the order the children finish;
- `waitForAll()`, `cancelAll()` and `isEmpty` are available.

The group's body runs in place, so it may update the enclosing function's variables. Children
still running when the body returns are awaited before the group returns.

```swift
func wordCount(_ text: String) async -> Int {
    text.split(separator: " ").count
}

let pages = ["the quick brown fox", "jumps over", "the lazy dog"]
var batches = 0
let words = await withTaskGroup(of: Int.self) { group in
    for page in copy pages {
        group.addTask { await wordCount(copy page) }
    }
    var total = 0
    for await n in group {
        total += n
    }
    batches += 1
    return total
}
print(words, batches)
```

```output
9 1
```

In a throwing group, the first error a child throws comes out of `next()`, so read the results
with `for try await`. When the body throws, the other children are cancelled.

Completion order is the same on every run here, but not in Swift. Portable code prints
order-independent results: sums, counts, sorted arrays.

## Task-local values

A `@TaskLocal static var` is a value that each task sees for itself. It reads as its default
until code binds it with `withValue` on its `$` projection, for the duration of a body:

- `Trace.$id.withValue(v) { … }` runs the body with `Trace.id` equal to `v`, and returns what
  the body returns. Bindings nest, and the old value is back when the body ends.
- A body that awaits is `async`, so the call is awaited: `await Trace.$id.withValue(v) { … }`.
  A throwing body makes the call throw.
- A task created inside the body inherits the values: `Task { … }`, `async let` and the children
  of a task group see them. `Task.detached { … }` does not.
- A binding belongs to its task. Other tasks that run while the body is suspended still see their
  own values.
- Assigning the variable is an error ("'id' is a get-only property"), as in Swift.

```swift
enum Trace {
    @TaskLocal static var requestID: String = "none"
}

func log(_ message: String) {
    print("[\(Trace.requestID)] \(message)")
}

func load(_ item: Int) async -> String {
    await Task.yield()
    return "item \(item) for \(Trace.requestID)"
}

log("starting")
await Trace.$requestID.withValue("r1") {
    log("handling")
    async let a = load(1)
    let b = Task { await load(2) }
    let c = Task.detached { await load(3) }
    print(await a)
    print(await b.value)
    print(await c.value)
}
log("done")
```

```output
[none] starting
[r1] handling
item 1 for r1
item 2 for r1
item 3 for none
[none] done
```

A task-local must be a `static var` of a type. A global `@TaskLocal var` is not supported yet,
and neither is a library's `public` one: a library keeps its task-locals internal and gives its
clients functions that bind and read them.

## Actors

An `actor` is a class whose mutable state other code reaches only with `await`. Inside the
actor, `self`'s members are used directly. From outside:
- reading a `var` or calling a method needs `await`;
- assigning to a property is an error;
- `let` properties and `nonisolated` members need no `await`. A stored `var` cannot be
  `nonisolated` ("'nonisolated' cannot be applied to mutable stored properties"), as in Swift;
  `nonisolated(unsafe)` turns the checks off for it.

```swift
actor Counter {
    let name: String
    var value = 0
    init(name: String) { self.name = name }
    func increment() -> Int {
        value += 1
        return value
    }
    nonisolated func label() -> String { "counter \(name)" }
}

let c = Counter(name: "hits")
_ = await c.increment()
print(await c.increment(), await c.value)
print(c.label())
```

```output
2 2
counter hits
```

```swift,fail
actor Counter {
    var value = 0
}
let c = Counter()
c.value = 3
```

```error
actor-isolated property 'value' can not be mutated from a nonisolated context
```

Code that runs outside the actor reaches `self`'s state as other code does, with `await`, even
inside the actor's declaration: a `nonisolated` method, a `@Sendable` closure, and the body of
`Task.detached { }` or of a task group's `addTask { }` (`async let x = self.count` awaits the
read for you). A plain closure, and `Task { }`, belong to the actor like the method that makes
them.

```swift,fail
actor Counter {
    var count = 0
    func share() -> @Sendable () -> Int {
        { self.count }
    }
}
```

```error
actor-isolated property 'count' can not be referenced from a Sendable closure
```

Actors are re-entrant, as in Swift. While a method is suspended at an `await`, other tasks can
run on the same actor and change its state. `balance += await f()` reads `balance` after the
suspension, so no update is lost. A value read before an `await` may be stale after it. Share
an actor with a task the way you share any class reference, with `copy`.

## Global actors

`@MainActor`, and a global actor the program declares (`@globalActor actor Storage { static let
shared = Storage() }`), isolate what they mark: a function, a type with its members and
extensions, a single member, or a closure (`{ @MainActor in … }`). A member marked `nonisolated`
opts out of its type's actor. A context gets its isolation from where it is written:
- a function or member has its own isolation, or its type's;
- a closure has its context's isolation, unless it names its own;
- `Task { … }` keeps its context's actor, and `Task.detached { … }` has none;
- the body of `await MainActor.run { … }` is on the main actor;
- top-level code that awaits is on the main actor, and other top-level code has none.

From outside an actor, its isolated code is checked as Swift checks it, with Swift's messages:
- A synchronous context cannot call an isolated function, initializer or function value
  (`let f: @MainActor () -> Int`), nor read an isolated `var`.
- An asynchronous context calls it, or reads it, with `await`.
- Nothing outside the actor can mutate an isolated `var`. `await MainActor.run { … }` gets onto
  the main actor to do that.

`let` properties, and stored properties of structs, can be read from anywhere. A type's
initializers, the implicit ones too, have the type's isolation. A closure written where a
global-actor function type is expected runs on that actor. A library's isolated declarations
are checked in its clients as in the library. Every task runs on the main thread, so isolation
changes what compiles, not how the program runs (with `--threads N`, it also decides where code
runs: see [Running tasks on several threads](#running-tasks-on-several-threads)).

A function can take an actor as an `isolated` parameter: it is then isolated to that actor, so
it reaches the actor's state without `await`, and callers outside the actor call it with
`await`:

```swift
actor Tally {
    var count = 0
}

func bumpTwice(_ t: isolated Tally) -> Int {
    t.count += 1
    t.count += 1
    return t.count
}

let tally = Tally()
print(await bumpTwice(tally))
print(await bumpTwice(tally))
```

```output
2
4
```

```swift
@globalActor actor Storage {
    static let shared = Storage()
}

@Storage func save(_ text: String) -> String { "saved \(text)" }

@MainActor final class Screen {
    var title = "home"
    func render() -> String { "[\(title)]" }
    nonisolated func kind() -> String { "screen" }
}

func refresh(_ screen: Screen) async {
    print(await save("draft"))
    print(await screen.render(), screen.kind())
    await MainActor.run { screen.title = "settings" }
}

let screen = Screen()
await refresh(screen)
print(screen.render())
```

```output
saved draft
[home] screen
[settings]
```

```swift,fail
@MainActor final class Screen {
    var title = "home"
}

func rename(_ screen: Screen) {
    screen.title = "settings"
}
```

```error
main actor-isolated property 'title' can not be mutated from a nonisolated context
```

## Sendable

`Sendable` marks values that can be shared between tasks that may run at the same time. On the
default executor every task runs on the main thread, so a Sendable value changes no output; it
changes what a value is allowed to be, as in Swift 6 (and, with `--threads N`, which tasks can
run in parallel):

- A struct or enum is Sendable when everything it stores is, without saying so (Swift infers
  this for a type that is not `public`). The standard value types are Sendable, and so are
  Arrays, Dictionaries, Sets, Optionals and tuples of Sendable values.
- A class is Sendable when it is `final`, declares `Sendable` (in its declaration or an
  extension), and its stored properties are all `let`s of Sendable types. Such a class is an
  `Arc` rather than an `Rc` (see [Classes](classes.md)). Anything else is an error, with Swift's
  messages.
- Actors are Sendable.
- A function type is Sendable when it is `@Sendable`. A `@Sendable` closure may run at the
  same time as itself, so it cannot change a variable it captured, and what it captures must be
  Sendable. It can be used where a plain closure is expected.
- A generic constraint `T: Sendable` accepts all of these, and not a class that is not
  Sendable or a value that holds one ("type 'C' does not conform to the 'Sendable'
  protocol").

```swift
final class Settings: Sendable {
    let name: String
    let retries: Int
    init(name: String, retries: Int) { self.name = name; self.retries = retries }
    func renamed(_ name: String) -> Settings { Settings(name: name, retries: retries) }
}

struct Job { let id: Int; let settings: Settings }

func share<T: Sendable>(_ value: T) -> T { value }

let settings = Settings(name: "sync", retries: 3)
let job = share(Job(id: 1, settings: settings))
let task = Task { job.settings.retries * 2 }
print(job.settings.name, share(settings) === settings, await task.value)
print(settings.renamed("backup").name)
```

```output
sync true 6
backup
```

```swift,fail
final class Counter: Sendable {
    var count = 0
}
```

```error
stored property 'count' of 'Sendable'-conforming class 'Counter' is mutable
```

A struct that stores `@Sendable` closures is Sendable too:

```swift
typealias Rule = @Sendable (Int) -> Bool

struct Validator {
    let rules: [Rule]
    func check(_ x: Int) -> Bool { rules.allSatisfy { $0(x) } }
}

func atMost(_ n: Int) -> Rule { { $0 <= n } }
func share<T: Sendable>(_ value: T) -> T { value }

let v = share(Validator(rules: [atMost(10), { $0 % 2 == 0 }]))
let task = Task { [4, 7, 12].filter { v.check($0) } }
print(await task.value)
```

```output
[4]
```

A `@Sendable` closure can capture an actor, but not a value that is not Sendable:

```swift,fail
final class Log { var lines: [String] = [] }

func logger(_ log: Log) -> @Sendable (String) -> Void {
    { log.lines.append($0) }
}
```

```error
capture of 'log' with non-Sendable type 'Log' in a '@Sendable' closure
```

`class C: @unchecked Sendable` tells Swift to trust that the class is safe to share, and a
`nonisolated(unsafe)` declaration turns the checks off for one variable, as in Swift. RustySwift
still checks at run time: such a class's `var`s, and a Sendable class's `nonisolated(unsafe)
var`s, trap on an access that overlaps a modification ("Simultaneous accesses to Box.n"), from
one thread or several, instead of racing.

```swift
final class Box: @unchecked Sendable {
    var n = 0
}

nonisolated(unsafe) var hits = 0

let box = Box()
let bump: @Sendable () -> Void = { box.n += 1; hits += 1 }
bump()
bump()
let task = Task { box.n * 10 }
print(await task.value, hits)
```

```output
20 2
```

`weak` and `unowned` references to a Sendable class work as for any class: properties, locals,
`[weak self]` and `[unowned x]` captures, and an `unowned let` stored in a Sendable class. So does
a class-constrained protocol that refines `Sendable`: its classes are all Sendable, so an
`any P` can hold them, be sent to other tasks, be held weakly, and be cast back with `as?`:

```swift
protocol Job: AnyObject, Sendable {
    func run() -> Int
}

final class Square: Job {
    let n: Int
    init(n: Int) { self.n = n }
    func run() -> Int { n * n }
}

final class Board {
    weak var current: (any Job)?
}

let board = Board()
var job: Square? = Square(n: 4)
board.current = job
let jobs: [any Job] = [job!, Square(n: 5)]
print(board.current?.run() ?? 0, jobs.map { $0.run() }, jobs[0] is Square)
let total = await Task.detached { jobs.reduce(0) { $0 + $1.run() } }.value
job = nil
print(total, board.current == nil, jobs.count)
```

```output
16 [16, 25] true
41 false 2
```

(`jobs` still holds the first object, so `board.current` is not `nil` yet.)

A Sendable class can also be used as `AnyObject` (identity, `as?`, `weak` and `unowned`
references included), conform to a class-constrained protocol that does not refine `Sendable`,
and be thrown as an `Error`.

What is not supported yet:
- `@unchecked Sendable` on a class with a superclass or subclasses, or with `weak` or
  `unowned` properties; with `--threads`, an `@unchecked Sendable` class
  whose stored properties are not all Sendable, or that has a `lazy var`;
- changing a `nonisolated(unsafe)` local variable from a `@Sendable` closure (the local is
  accepted, but the closure still cannot change it);
- `@Sendable` on an `async` function type is accepted but changes nothing yet, so a Sendable
  class cannot store such a closure.

## Running tasks on several threads

`rustyswift run --threads 4 app.swift` (also `build` and `test`, and `rustyswiftc --threads 4`)
runs the program's tasks on the threaded executor, with 4 worker threads; `--threads auto` uses
one per CPU. A package opts in with its manifest:

```toml
[async]
threads = 4
```

Without it, nothing changes: tasks run on the default single-threaded executor, and the program
is compiled exactly as before. The main thread is one of the workers. Which tasks run in
parallel follows from what they hold, as Swift decides from Sendable and actor isolation:

- A task whose state is Sendable can run on any worker, and can move to another worker at each
  `await`: `Task.detached`, the children of a task group, `async let`, and `Task { }` in
  nonisolated code.
- A task that holds a value that is not Sendable (an object of a class that is not Sendable, a
  closure, an `AsyncThrowingStream`) stays on the thread that started it. An `AsyncStream` of
  Sendable elements and its continuation are Sendable: producers on several workers can yield
  into one stream. It still runs
  concurrently with the other tasks there, but not at the same time as them. When Swift 6 would
  reject such a capture (the value is used again after the task starts, "sending … risks causing
  data races"), the compiler warns, and the task runs on one thread; see "Region isolation"
  below.
- Each actor runs one job at a time, on whichever worker the task that calls it is on: an actor
  can be created on one worker and used from tasks on others, and two actors run in parallel.
  At each `await` inside an actor's method the actor is free for other calls, as in Swift
  (reentrancy), and a task that already runs on the actor never waits for it.
- `Task { }` in top-level code or a `@MainActor` function inherits that isolation, as in Swift,
  and runs on the main thread. In an actor's method, or in code isolated to another global actor,
  it runs on that actor once the code that created it suspends or ends.
- Code isolated to `@MainActor` runs on the main thread: a task that awaits it moves there for
  the call, and other tasks keep running on the other workers. Each global actor the program
  declares (`@globalActor`) has its own queue, like an actor's, and runs on any worker. The
  global actor's own instance (`Storage.shared`) runs its methods on that same queue, and so does
  an `async` closure isolated to the global actor (`{ @Storage in … }`, `Task { @Storage in … }`).
- Global and `static` variables are shared by all threads when their type is Sendable; their
  global actor makes sure that one task at a time uses them. A variable of another type stays
  on the main thread, and a task on another worker that uses it traps ("global variable 'x'
  used from a thread other than the main thread"); Swift 6 rejects such a program when it
  compiles it.
- A `static var`, or a global `var` outside the main file, must be isolated to a global actor
  (`@MainActor static var`) or be `nonisolated(unsafe)`, as in Swift 6; otherwise the compiler
  says "static property 'x' is not concurrency-safe because it is nonisolated global shared
  mutable state". A `let` and a `@TaskLocal` are fine. A `nonisolated(unsafe)` variable of a
  Sendable type is shared by all threads, and an access that overlaps a modification traps. The global variables of the main file belong to the main actor, as
  in Swift.
- Capturing a value that is not Sendable in a `@Sendable` closure is "capture of 'x' with
  non-Sendable type 'C' in a '@Sendable' closure", and changing a captured `var` there is
  "mutation of captured var 'x' in concurrently-executing code", in both modes, as in Swift.

```swift,run,threads
enum Limits {
    static let chunk = 25_000
}

func primes(in range: Range<Int>) -> Int {
    var n = 0
    for k in range where k > 1 {
        var p = true
        var d = 2
        while d * d <= k {
            if k % d == 0 { p = false; break }
            d += 1
        }
        if p { n += 1 }
    }
    return n
}

let counts = await withTaskGroup(of: (Int, Int).self) { group in
    for c in 0..<4 {
        group.addTask { (c, primes(in: c * Limits.chunk..<(c + 1) * Limits.chunk)) }
    }
    var all: [(Int, Int)] = []
    for await r in group { all.append(r) }
    return all.sorted { $0.0 < $1.0 }
}
for (c, n) in counts { print("chunk \(c): \(n) primes") }
print("total:", counts.reduce(0) { $0 + $1.1 })
```

```output
chunk 0: 2762 primes
chunk 1: 2371 primes
chunk 2: 2260 primes
chunk 3: 2199 primes
total: 9592
```

Actors keep their state consistent across workers. Here 8 tasks move money between 4 accounts
at once; no transfer is lost and none overdraws an account:

```swift,run,threads
actor Account {
    private(set) var balance: Int
    init(balance: Int) { self.balance = balance }

    func withdraw(_ amount: Int) -> Bool {
        guard balance >= amount else { return false }
        balance -= amount
        return true
    }
    func deposit(_ amount: Int) { balance += amount }
}

func transfer(_ amount: Int, from a: Account, to b: Account) async -> Bool {
    guard await a.withdraw(amount) else { return false }
    await b.deposit(amount)
    return true
}

let accounts = (0..<4).map { _ in Account(balance: 1_000) }
let moved = await withTaskGroup(of: Int.self) { group in
    for t in 0..<8 {
        group.addTask {
            var n = 0
            for i in 0..<500 {
                let from = accounts[(t + i) % 4], to = accounts[(t + i + 1) % 4]
                if await transfer(7, from: from, to: to) { n += 1 }
            }
            return n
        }
    }
    var all = 0
    for await n in group { all += n }
    return all
}
var total = 0
for a in accounts { total += await a.balance }
print("total:", total, "transfers:", moved > 0)
```

```output
total: 4000 transfers: true
```

What the threaded executor guarantees, and what it does not:
- **No data races.** Only values that are `Send` in Rust cross threads, and rustc checks it;
  nothing in the runtime uses `unsafe`.
- **Order.** With more than one worker, the order in which tasks run, and so the order of lines
  that different tasks print, changes from run to run, as in Swift. A program whose output must
  not change sorts its results or joins its tasks before printing, as the sample above does.
  Each `print` writes its whole line at once, so lines never mix. `--threads 1` runs the threaded
  executor on one worker and prints exactly what the default executor prints.
- **Cancellation, task groups, `async let`, `Task.sleep` and task-local values** work as on the
  default executor, on any worker. A task-local value must be Sendable.
- **Traps.** A trap in a task on any worker stops the program, as a trap on the main thread does.
  When every task is waiting and nothing can resume them, the program traps, as before.
- **Not yet:** `@Sendable async` closures that cross threads (they keep a task on its worker);
  `AsyncThrowingStream` continuations shared between threads. A library and the program that imports it must be compiled for the same executor; a
  package does that for its dependencies.

### Region isolation

`Task { }`, `Task.detached { }` and `group.addTask { }` take their closure as a `sending`
parameter (SE-0414): the closure, and every value that is not Sendable which it captures, must
not be reachable from the code that starts the task any more. Swift 6 reports two errors, and
so does `rustyswiftc -swift-version 6` (or `-language-mode 6`), at the same places:

```swift,fail,swift6
final class Counter {
    var n = 0
    func bump() { n += 1 }
}

func work() async {
    let c = Counter()
    let t = Task { c.bump() }   // error: sending value of non-Sendable type '() async -> ()'
    await t.value               //        risks causing data races
    print(c.n)                  // note: access can happen concurrently
}

func start(_ c: Counter) {
    Task { c.bump() }           // error: passing closure as a 'sending' parameter risks causing
}                               // data races between code in the current isolation context and
                                // concurrent execution of the closure
```

```error
error: sending value of non-Sendable type '() async -> ()' risks causing data races
error: passing closure as a 'sending' parameter risks causing data races between code in the current isolation context and concurrent execution of the closure
```

The first is a local the task captures and the function uses afterwards, directly or through a
value made from it (a struct that stores it, a closure that captures it), on any path; in a
loop, the next iteration counts. The second is a capture of something the function's own code
can still reach: a parameter, a value its enclosing closure captured, or `self` when its class
is not Sendable. Values that are Sendable (numbers, strings, structs of them, Sendable classes,
actors) are never a problem, and neither is a task that is the last to use its values:

```swift,run,swift6
final class Counter {
    var n = 0
    func bump() { n += 1 }
}

func moved() async {
    let c = Counter()
    let t = Task.detached { c.bump(); return c.n }
    print(await t.value)
}

await moved()
```

```output
1
```

`Task { }` in code isolated to the main actor (or another global actor), and in an actor's
method when its closure uses `self`, runs on that actor, so nothing is sent.

Without `-swift-version 6`, as in swiftc's default Swift 5 mode, these are not reported. With
`--threads` or `-strict-concurrency=complete` they are warnings ("…; this is an error in the
Swift 6 language mode"): with the threaded executor, such a task stays on the worker that
started it.

A value is also sent when it is passed to code with another isolation (an actor's method or
initializer, a function isolated to a global actor, or, from isolated code, a nonisolated
`async` function), into an `async let`, or as an argument for a `sending` parameter (SE-0430).
It must not be used afterwards (for an `async let`, until its value is read), and a value the
calling code's isolation holds, such as a parameter, must not be sent at all:

```swift,fail,swift6
final class Box { var n = 0 }
actor Store { func keep(_ b: Box) { _ = b } }
func adopt(_ b: sending Box) { _ = b }

func store(_ s: Store) async {
    let b = Box()
    await s.keep(b)   // error: sending 'b' risks causing data races
    print(b.n)        // note: access can happen concurrently
}

func forward(_ p: Box) {
    adopt(p)          // error: sending 'p' risks causing data races
}
```

```error
error: sending 'b' risks causing data races
error: sending 'p' risks causing data races
```

A `sending` parameter is a value nothing else holds, so a task may take it:

```swift,run,swift6
final class Box { var n = 0 }

func detach(_ b: sending Box) async -> Int {
    let t = Task { b.n += 1; return b.n }
    return await t.value
}

print(await detach(Box()))
```

```output
1
```

In top-level code, swiftc checks the closures (a `Task { }`, a task group's body), which run on
the main actor, and in which the top-level variables are the main actor's: a task may not send
one. It does not check the top-level statements themselves, and neither does `rustyswiftc`.

The receiver of a method is sent along with its arguments when the method has another
isolation: a nonisolated `async` method (or protocol requirement) called from isolated code, or
a method isolated to a global actor called on a value that is not Sendable. So is a closure
value's argument, by the closure's type (`@MainActor (Box) async -> Void` runs on the main
actor; a plain `(Box) async -> Void`, called from isolated code, on the global executor), and a
closure literal that isolated code passes to such a function. A requirement of a protocol
isolated to a global actor (`@MainActor protocol Screen`) is that actor's:

```swift,fail,swift6
final class Box {
    var n = 0
    func load() async -> Int { n }
}
protocol Job { func run(_ b: Box) async -> Int }

@MainActor func show(_ b: Box, _ job: any Job) async {
    _ = await b.load()        // error: sending 'b' risks causing data races
    _ = await job.run(Box())  // error: sending 'job' risks causing data races
}
```

```error
error: sending 'b' risks causing data races
error: sending 'job' risks causing data races
```

A closure isolated to a global actor (`Task { @MainActor in … }`) sends each value it captures to
that actor on its own, unless the code that starts it already runs there: a later use is
"sending 'b' risks causing data races" at the value's first use in the closure, with "'b' is
captured by a main actor-isolated closure. main actor-isolated uses in closure may race against
later nonisolated uses". A nested function uses what it captures wherever it is called or used
as a value: a task that calls it captures those values, and a call merges them with its
arguments and result.

## Async protocol requirements and function parameters

A protocol can require `async` methods. Structs, classes and actors conform with `async`
methods, and generic code and `any P` values call them with `await`. Used as `any P`, an
`async` requirement's parameters cannot be `borrowing` or `inout` (its future may borrow only
the value it is called on).

A parameter of `async` function type is called with `await`. A closure passed to it can
`await` and can update the variables it captures, as a non-escaping closure can.

```swift
protocol Source {
    func next() async -> Int
}
struct Numbers: Source {
    func next() async -> Int { 7 }
}

func sumTwo(_ s: some Source) async -> Int {
    await s.next() + s.next()
}

func repeatTwice(_ op: () async -> Int) async -> Int {
    await op() + op()
}

var calls = 0
print(await sumTwo(Numbers()))
print(await repeatTwice {
    calls += 1
    return calls
})
```

```output
14
3
```

An `@escaping` async parameter may be stored or shared, so the calls of tasks that use it may
overlap (`group.addTask { await transform(x) }`). Such a closure cannot update the variables it
captures, just like a `@Sendable` one.

## Stored and returned async closures

An async closure is a value like any other closure. It can be stored in a variable, a property,
an array or a dictionary, returned from a function, and passed on. Each call is awaited, with
`try` for a throwing one. A closure literal that awaits is `async` without being annotated, as
in Swift: `let f = { await work() }` is a `() async -> Int`.

```swift
enum CheckError: Error { case tooLow(Int) }

func minimum(_ floor: Int) -> (Int) async throws -> Int {
    return { x in
        if x < floor { throw CheckError.tooLow(x) }
        return x
    }
}

func makeCounter() -> () async -> Int {
    var n = 0
    return {
        n += 1
        return n
    }
}

struct Rule {
    let name: String
    let check: (Int) async throws -> Int
}

let rules = [Rule(name: "min 5", check: minimum(5)), Rule(name: "any", check: { $0 })]
for rule in rules {
    do {
        print(rule.name, try await rule.check(3))
    } catch {
        print(rule.name, "failed: \(error)")
    }
}

let next = makeCounter()
print(await next(), await next())

let steps: [(Int) async -> Int] = [{ $0 + 1 }, { $0 * 10 }]
var v = 1
for step in steps {
    v = await step(v)
}
print(v)
```

```output
min 5 failed: tooLow(3)
any 3
1 2
20
```

A stored closure is shared, as in Swift: copying it copies a reference, and a task that calls it
holds its own reference. A closure that changes a variable it captured keeps that variable
itself (`makeCounter` above); two calls of it that overlap in different tasks trap, where Swift
6 would reject the program.

## Async sequences and streams

`for await x in seq` works over any value with a `makeAsyncIterator()` method whose iterator
has an async `next() -> Element?`. That covers your own `AsyncSequence` conformances and
`AsyncStream`. A `next()` that throws is read with `for try await`. The iterator is usually a
nested type named `AsyncIterator`, which binds the associated type as in Swift.

```swift
struct Countdown: AsyncSequence {
    typealias Element = Int
    let start: Int

    struct AsyncIterator: AsyncIteratorProtocol {
        var current: Int

        mutating func next() async -> Int? {
            if current <= 0 { return nil }
            current -= 1
            return current + 1
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(current: start)
    }
}

for await n in Countdown(start: 3) {
    print(n)
}
```

```output
3
2
1
```

A function can take any async sequence as a generic parameter (`S: AsyncSequence`, or
`some AsyncSequence`). `S.Element` and `S.AsyncIterator` name its types, and
`where S.Element == Int` constrains the element. Swift 5 does not know whether a generic
sequence throws, so the loop over one is `for try await`, and `next()` on its iterator is
`try await`. Wrappers over another sequence are written as in Swift, with a nested iterator
over `Base.AsyncIterator`:

```swift
struct Doubled<Base: AsyncSequence>: AsyncSequence where Base.Element == Int {
    typealias Element = Int
    let base: Base

    struct AsyncIterator: AsyncIteratorProtocol {
        var inner: Base.AsyncIterator

        mutating func next() async throws -> Int? {
            guard let x = try await inner.next() else { return nil }
            return x * 2
        }
    }

    func makeAsyncIterator() -> AsyncIterator {
        AsyncIterator(inner: base.makeAsyncIterator())
    }
}

func collect<S: AsyncSequence>(_ s: S) async throws -> [S.Element] {
    var out: [S.Element] = []
    for try await x in s {
        out.append(x)
    }
    return out
}

let numbers = AsyncStream<Int> { continuation in
    for n in 1...3 {
        continuation.yield(n)
    }
    continuation.finish()
}
print(try await collect(Doubled(base: numbers)))
```

```output
[2, 4, 6]
```

The standard operators work on any async sequence (your own, a stream, a generic `S`):
`map`, `filter`, `compactMap`, `prefix(_:)`, `prefix(while:)`, `dropFirst(_:)` and
`drop(while:)` return a new sequence, read lazily each time it is iterated, and
`reduce(_:_:)`, `reduce(into:_:)`, `first(where:)`, `contains(_:)`, `contains(where:)`,
`allSatisfy(_:)`, `min()` and `max()` are `await`ed (`try await` over a sequence whose
iterator throws). Their closures are synchronous: one that `await`s is an error.

An `AsyncStream` is fed through its continuation:
- `yield(_:)` adds an element.
- `finish()` ends the stream. So does releasing the last copy of the continuation.
- `AsyncThrowingStream` also has `finish(throwing:)`, which the consumer's `for try await`
  rethrows.
- `AsyncStream.makeStream(of:)` returns the stream and its continuation as a pair.

Cancelling the consuming task ends its loop.

```swift
let squares = AsyncStream<Int> { continuation in
    Task {
        for i in 1...3 {
            continuation.yield(i * i)
            await Task.yield()
        }
        continuation.finish()
    }
}
for await s in squares {
    print(s)
}

let (events, sink) = AsyncStream.makeStream(of: String.self)
sink.yield("start")
sink.yield("stop")
sink.finish()
for await e in events {
    print(e)
}
```

```output
1
4
9
start
stop
```

A stream keeps the elements that no one is waiting for in a buffer. Its buffering policy, given
when it is made (`AsyncStream(Int.self, bufferingPolicy: …) { … }` or
`makeStream(of:bufferingPolicy:)`), limits that buffer:
- `.unbounded` keeps every element. This is the default.
- `.bufferingOldest(n)` keeps the first `n`. A newer element is dropped.
- `.bufferingNewest(n)` keeps the last `n`. The oldest one is dropped to make room.

An element yielded while the consumer waits goes straight to it and takes no room. `yield`
returns what happened, which a program can switch over or ignore:
- `.enqueued(remaining:)` gives the room left (`Int.max` when unbounded).
- `.dropped(element)` gives the element the policy dropped.
- `.terminated` means the stream has ended, so the element went nowhere.

`continuation.onTermination` is called once, when the stream ends:
- `.finished` after `finish()`. A throwing stream's `.finished(error)` carries the error that
  `finish(throwing:)` was given.
- `.cancelled` when the consumer goes away: its task is cancelled, or the last copy of the
  stream and its iterator is gone.

```swift
let (readings, sensor) = AsyncStream.makeStream(of: Int.self, bufferingPolicy: .bufferingNewest(2))
sensor.onTermination = { how in
    print("ended:", how)
}
for value in [10, 11, 12] {
    switch sensor.yield(value) {
    case .enqueued(let remaining):
        print(value, "kept, room for", remaining)
    case .dropped(let old):
        print(value, "kept, dropped", old)
    case .terminated:
        print(value, "too late")
    @unknown default:
        break
    }
}
sensor.finish()
if case .terminated = sensor.yield(13) {
    print("13 too late")
}
for await value in readings {
    print("read", value)
}
```

```output
10 kept, room for 1
11 kept, room for 0
12 kept, dropped 10
ended: finished
13 too late
read 11
read 12
```

The enums are Swift's, and they are not frozen. A `switch` over one without
`@unknown default:` compiles, as in Swift 5. In this case Swift 5 warns and Swift 6 rejects the
switch.

`withCheckedContinuation` and `withCheckedThrowingContinuation` bridge callback-based code.
The body runs at once, and the call waits until the continuation is resumed with
`resume(returning:)`, `resume()` or `resume(throwing:)`. Resuming twice traps, and a
continuation that is never resumed leaves its task waiting forever (the executor's deadlock
trap).

```swift
func lookup(_ key: String, completion: (Int?) -> Void) {
    completion(key == "answer" ? 42 : nil)
}

enum LookupError: Error { case missing }

func lookup(_ key: String) async throws -> Int {
    try await withCheckedThrowingContinuation { continuation in
        lookup(key) { value in
            if let value = value {
                continuation.resume(returning: value)
            } else {
                continuation.resume(throwing: LookupError.missing)
            }
        }
    }
}

print(try await lookup("answer"))
do {
    _ = try await lookup("question")
} catch {
    print("failed:", error)
}
```

```output
42
failed: missing
```

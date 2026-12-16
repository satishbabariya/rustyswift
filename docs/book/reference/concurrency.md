# Concurrency

tswift has Swift's structured concurrency:
- `async`/`await`;
- `Task`, `async let`;
- task groups;
- cancellation and `Task.sleep`;
- actors.

`async func` is a Rust `async fn`, and `await` is `.await`. A small executor in the tswift
runtime runs all tasks on the main thread, in a fixed order. Every run of a program therefore
prints the same output, though Swift itself makes no such promise. The design is described in
[docs/DESIGN.md](../../DESIGN.md), "Concurrency".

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
`try await`. `Task.detached { … }` is the same on one thread. A priority argument is accepted
and ignored.

A task body owns what it captures, like any escaping closure. Write `copy x` inside it to give
the task its own copy and keep using `x` outside. Mutating a captured `var` is an error, as in
Swift 6: return the value from the task instead.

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
at that point; tswift does not.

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

## Actors

An `actor` is a class whose mutable state other code reaches only with `await`. Inside the
actor, `self`'s members are used directly. From outside:
- reading a `var` or calling a method needs `await`;
- assigning to a property is an error;
- `let` properties and `nonisolated` members need no `await`.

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

Actors are re-entrant, as in Swift. While a method is suspended at an `await`, other tasks can
run on the same actor and change its state. `balance += await f()` reads `balance` after the
suspension, so no update is lost. A value read before an `await` may be stale after it. Share
an actor with a task the way you share any class reference, with `copy`.

`@MainActor` is accepted and has no effect, since every task already runs on the main thread.
`await MainActor.run { … }` runs its body.

## Async protocol requirements and function parameters

A protocol can require `async` methods. Structs, classes and actors conform with `async`
methods, and generic code calls them with `await`. A protocol with an `async` requirement
cannot be used as `any P` yet; use a generic parameter or `some P`.

A parameter of `async` function type is called with `await`. A closure passed to it can
`await` and can update the variables it captures, as a non-escaping closure can. Async function
types are supported only as parameter types: a stored or returned async closure is not
supported yet.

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

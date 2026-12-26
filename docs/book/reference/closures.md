# Closures

Closures have Swift's syntax and Rust's semantics. A closure is a Rust closure; it captures
variables by borrowing them or by moving them into itself. A variable that an escaping closure
changes, or that changes after an escaping closure captured it, is shared through a box, as in
Swift ([below](#escaping-closures-share-the-variables-they-change)).

## Syntax

```swift
let add = { (a: Int, b: Int) -> Int in a + b }
let square: (Int) -> Int = { x in x * x }
let triple: (Int) -> Int = { $0 * 3 }
print(add(1, 2), square(4), triple(5))

let numbers = [5, 3, 8]
print(numbers.sorted(by: { a, b in a > b }))
print(numbers.map { $0 * 10 })
print(numbers.reduce(0, +))
```

```output
3 16 15
[8, 5, 3]
[50, 30, 80]
16
```

- Parameter and return types can be omitted when the context gives them.
- `$0`, `$1`, … are the implicit parameter names.
- A single-expression body is returned implicitly. Where the closure's function type returns
  `Void`, the expression's value is discarded, as in Swift: `xs.forEach { log.add($0) }` calls a
  method that returns a value, and a task group of `Void` children takes
  `group.addTask { continuation.yield(i) }`.
- A **trailing closure** is written after the call's parentheses (or instead of them, when it is
  the only argument).
- An operator can be passed where a two-argument function is expected: `reduce(0, +)`,
  `sorted(by: <)`.

A trailing closure passed to a standard-library method gets the label of that method's closure
parameter, so `sorted { }` is `sorted(by:)` and `first { }` is `first(where:)`. A closure over a
sequence of tuples can name the tuple's components as separate parameters:

```swift
let xs = [3, 1, 2]
print(xs.sorted { $0 > $1 }, xs.first { $0 < 3 }!, xs.contains { $0 == 2 })

let pairs = [(1, "a"), (2, "b")]
print(pairs.map { n, s in "\(s)\(n)" }, zip([1, 2], [10, 20]).map { $1 - $0 })
let ages = ["ann": 31]
ages.forEach { (name, age) in print(name, age) }
```

```output
[3, 2, 1] 1 true
["a1", "b2"] [9, 18]
ann 31
```

## Function types and where closures live

| where a function type appears | Rust type | notes |
|---|---|---|
| a parameter `f: (A) -> B` | `impl Fn(A) -> B` | a generic parameter: no allocation, statically dispatched |
| a variable, constant, field, array element or enum payload | `Rc<dyn Fn(A) -> B>` | reference-counted; copying it shares the same closure |
| a return type `-> (A) -> B` | `impl FnMut(A) -> B` | the closure owns its captures (`move`) |

A parameter of a function type can be `inout`: `(inout T) -> Void` is a closure that takes
`&mut T`, and `$0` (or a named parameter) changes the caller's variable. An initializer can be
passed where a function is expected, as in `map(String.init)` or `compactMap(Int.init)`:

```swift
func apply(_ f: (inout Int) -> Void) -> Int { var x = 1; f(&x); return x }
print(apply { $0 += 41 })
print([1, 2].map(String.init), ["4", "x"].compactMap(Int.init))
```

```output
42
["1", "2"] [4]
```

A closure that returns a closure (currying) returns a stored closure, so the inner one is
reference-counted too:

```swift
func curried() -> (Int) -> (Int) -> Int {
    return { a in { b in a * b } }
}
let times4 = curried()(4)
print(times4(5), curried()(2)(3))
```

```output
20 6
```

The inner closure copies what it captures from the outer one, so a curried function can be called
any number of times, also with values that are not `Copyable` and with an `@escaping` function
parameter. A stored closure named where another is stored (an array element, a `reduce`
accumulator) is a second reference to the same closure:

```swift
func curry<A, B, C>(_ f: @escaping (A, B) -> C) -> (A) -> (B) -> C {
    return { a in { b in f(a, b) } }
}
func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C {
    return { g(f($0)) }
}
func join(_ a: String, _ b: String) -> String { a + "-" + b }
func add(_ a: Int, _ b: Int) -> Int { a + b }

let greet = curry(join)("hi")
print(greet("ann"), greet("bob"))
let inc = curry(add)(1)
let steps: [(Int) -> Int] = [inc, inc, compose(inc, { $0 * 10 })]
let all = steps.reduce({ (n: Int) in n }) { acc, f in compose(acc, f) }
print(all(0), inc(41))
```

```output
hi-ann hi-bob
30 42
```

So a struct can store a closure, and an array of closures can be copied:

```swift
struct Op {
    let name: String
    let apply: (Int) -> Int
}

func twice(_ f: (Int) -> Int, _ x: Int) -> Int { f(f(x)) }

let ops = [Op(name: "inc", apply: { $0 + 1 }), Op(name: "double", apply: { $0 * 2 })]
for op in borrow ops {
    print(op.name, op.apply(10))
}
print(twice({ $0 + 3 }, 1))
```

```output
inc 11
double 20
7
```

A named function, a closure stored in a variable or field, and a function-typed parameter can all
be passed to a function-typed parameter:

```swift
func apply(_ f: (Int) -> Int, _ x: Int) -> Int { f(x) }
func double(_ x: Int) -> Int { x * 2 }
let square: (Int) -> Int = { $0 * $0 }

print(apply(double, 5), apply(square, 5), [1, 2, 3].map(square))
```

```output
10 25 [1, 4, 9]
```

A function-typed parameter is lent, not moved, when it is passed on (to another function or to
a standard-library method), so it can be passed again, also by a recursive function:

```swift
func apply(_ xs: [Int], _ f: (Int) -> Int) -> [Int] { xs.map(f) }
func applyTwice(_ xs: [Int], _ f: (Int) -> Int) -> [Int] { apply(apply(xs, f), f) }
print(applyTwice([1, 2], { $0 * 10 }))
```

```output
[100, 200]
```

A closure parameter may change what its caller's closure captured, as in Swift:

```swift
func runTwice(_ f: () -> Void) {
    f()
    f()
}
var hits = 0
runTwice { hits += 1 }
print(hits)
```

```output
2
```

## Capturing

A closure that is called where it is written (a non-escaping argument such as `map`'s) **borrows**
the variables it uses, mutably if it changes them:

```swift
let offset = 100
var calls = 0
let shifted = [1, 2, 3].map { (x: Int) -> Int in
    calls += 1
    return x + offset
}
print(shifted, calls, offset)
```

```output
[101, 102, 103] 3 100
```

A closure that is stored or returned (an *escaping* closure) **moves** the variables it captures
into itself. A captured variable that the enclosing scope uses again is copied into the closure
instead (the `implicit-copy` lint reports it):

```swift
var handlers: [() -> String] = []
let name = "bob"
handlers.append({ "hi \(name)" })
print(name, handlers[0]())
```

```output
bob hi bob
```

With `--no-implicit-copies`, the variable is gone after the capture, unless it is `Copyable`:

```swift,fail,explicit
var handlers: [() -> String] = []
let name = "bob"
handlers.append({ "hi \(name)" })
print(name)
```

```error
borrow of moved value: `name`
value moved into closure here
```

Capture a copy instead: `let n = copy name` before the closure, and use `n` inside it.

The closure passed to `std.thread.spawn` is escaping in the same way: it runs on another thread,
after the function may have returned, so it owns what it captures. A captured `Arc` that the
function uses again is copied, which is the new reference to the shared value a thread needs:

```swift
func run() -> Int {
    let total = std.sync.Arc.new(std.sync.Mutex.new([Int]()))
    var workers: [std.thread.JoinHandle<Void>] = []
    for i in 1...3 {
        workers.append(std.thread.spawn {
            total.lock().unwrap().push(i * i)
        })
    }
    for w in workers {
        w.join().unwrap()
    }
    return total.lock().unwrap().iter().sum()
}
print(run())
```

```output
14
```

A value that the function does not use again is not copied: the closure takes it. This also holds
for a value that cannot be copied, such as a channel's `Receiver`. A `[rx]` capture-list entry is
taken in the same way when `rx` is not used after the closure is created. The `thread.spawn`
closure runs once, so a `for` loop in it can consume the captured value it iterates:

```swift
func run() -> Int {
    let (tx, rx) = std.sync.mpsc.channel<Int>()
    let worker = std.thread.spawn {
        var total = 0
        for n in rx { total += n }
        return total
    }
    for i in 1...4 { tx.send(i).unwrap() }
    drop(tx)
    return worker.join().unwrap()
}
print(run())
```

```output
10
```

Mark a closure parameter `@escaping` when the function stores it or returns it. A closure passed
for it owns its captures (it is a `move` closure), and the function can store the parameter in a
property, variable or collection. A closure that a function returns can be stored the same way, and
a stored closure can be passed to `sorted(by:)` and the other standard-library methods:

```swift
struct Bus {
    var handlers: [(Int) -> String] = []
    mutating func on(_ h: @escaping (Int) -> String) { handlers.append(h) }
}
func makeLabeler(prefix: String) -> (Int) -> String {
    { "\(prefix)\($0)" }
}
var bus = Bus()
bus.on { "tick \($0)" }
bus.on(makeLabeler(prefix: "#"))
let byLength: (String, String) -> Bool = { $0.count < $1.count }
print(bus.handlers.map { $0(7) }, ["ccc", "a"].sorted(by: byLength))
```

```output
["tick 7", "#7"] ["a", "ccc"]
```

A stored closure is shared: a returned closure that changes its captures keeps doing so after it is
stored, and calling it again while it is still running stops the program with an exclusivity error.
`copy` of an `@escaping` parameter (`let first = copy change`) is a second reference to the same
shared closure, as for a stored one.

## Autoclosures

An `@autoclosure` parameter takes an expression and wraps it in a closure, `() -> T`, so the
function decides whether, and how often, the expression is evaluated. The caller writes a plain
argument, not braces. A default value is wrapped the same way. `@autoclosure @escaping` lets the
function keep the closure:

```swift
func trace(_ value: Int) -> Int {
    print("evaluated \(value)")
    return value
}
func check(_ condition: @autoclosure () -> Bool, _ message: @autoclosure () -> String = "failed") {
    if !condition() { print(message()) }
}
func or<T>(_ value: T?, _ fallback: @autoclosure () -> T) -> T {
    if let value { return value }
    return fallback()
}
check(1 < 2, "never built: \(trace(1))")
check(1 > 2, "built: \(trace(2))")
print(or(5, trace(3)), or(nil, trace(4)))
```

```output
evaluated 2
built: 2
evaluated 4
5 4
```

A variable passed for an `@autoclosure` parameter is copied when the closure is called, so it is
neither moved into the closure nor copied unless the function asks for it. The standard
library's `assert`, `precondition`, `preconditionFailure`, `assertionFailure` and `fatalError` take
their conditions and messages this way, as in Swift ([errors](errors.md#traps)).

## Closures that change their captures

A closure that changes a captured variable is a Rust `FnMut`; calling it changes the closure
itself. A `let` holding a closure (or a function's returned closure) is declared mutable behind the
scenes, so `let` works as in Swift:

```swift
var count = 0
let increment = { count += 1 }
increment()
increment()
print(count)
```

```output
2
```

Each call of a function that returns a closure makes a new variable for it: two counters made by
the same function are independent.

```swift
func makeCounter(start: Int) -> () -> Int {
    var count = start
    return {
        count += 1
        return count
    }
}

let a = makeCounter(start: 0)
let b = makeCounter(start: 10)
print(a(), a(), b(), a())

func makeGreeter(_ name: String) -> () -> String {
    return { "hi \(name)" }
}
let greet = makeGreeter("ann")
print(greet())
```

```output
1 2 11 3
hi ann
```

Reading `count` between two calls of `increment` sees each change, as in Swift: the closure and
the code around it share `count` in a box ([below](#escaping-closures-share-the-variables-they-change)).

```swift
var total = 0
let add = { total += 5 }
add()
print(total)
add()
print(total)
```

```output
5
10
```

## Escaping closures share the variables they change

A closure that escapes (one that is returned, stored, or passed to an `@escaping` parameter, and a
nested function used that way) shares a variable it captures with the code that made it when
either side changes it. The variable lives in a box, `Rc<rustyswift_rt::Field<T>>`, that both
use, so a change on one side is seen on the other, as in Swift:

```swift
final class Button {
    var actions: [() -> Void] = []
    func onTap(_ f: @escaping () -> Void) { actions.append(f) }
    func tap() { for a in actions { a() } }
}

func run() {
    var taps = 0
    let b = Button()
    b.onTap { taps += 1 }
    b.onTap { print("seen", taps) }
    b.tap()
    taps += 10
    b.tap()
    print("taps", taps)
}
run()
```

```output
seen 1
seen 12
taps 12
```

A variable no escaping closure captures, or that nothing changes once one has, is not boxed: it
keeps the plain lowering. A `[n]` capture-list entry copies the value when the closure is made.
The box is not shared between threads: a `@Sendable` closure, or an escaping `async` one, cannot
change what it captures, as in Swift 6 ("mutation of captured var in concurrently-executing
code"). A recursive nested function that uses a boxed variable takes the box as a parameter, so
it shares the variable too.

## How this differs from Swift

- Swift closures share every captured variable through a heap box. A RustySwift closure that does
  not escape borrows its captures as a Rust closure does; an escaping one shares, through a box,
  the variables it or the enclosing code changes, and copies the others.
- A closure that does not escape and mutates its captures borrows them mutably while it is alive.
- A global variable is not captured: a closure that names one reads and writes the global itself,
  as in Swift. A top-level `var` that a stored closure in top-level code names (assigned to a
  property, put in an array, or passed to an `@escaping` parameter: `button.onTap = { taps += 1 }`)
  is such a global too, so the closure can change it.
- An escaping closure moves the non-`Copyable` values it uses.
- Capture lists (`[weak self]`, `[unowned self]`, `[x]`) are supported; see
  [Classes](classes.md#closures-and-capture-lists).
- A closure passed to a standard-library algorithm (`map`, `filter`, `sorted(by:)`, `reduce`,
  `split(whereSeparator:)` and the others) can throw, as can closures for your own throwing and
  `rethrows` functions; see [Errors](errors.md#throwing-closures-and-rethrows).

# Closures

Closures have Swift's syntax and Rust's semantics. A closure is a Rust closure; it captures
variables by borrowing them or by moving them into itself, and there are no shared, mutable capture
boxes.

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
- A single-expression body is returned implicitly.
- A **trailing closure** is written after the call's parentheses (or instead of them, when it is
  the only argument).
- An operator can be passed where a two-argument function is expected: `reduce(0, +)`,
  `sorted(by: <)`.

Trailing closures currently lose the argument label of the parameter they are passed to, so a call
like `xs.sorted { $0 > $1 }` or `xs.first { $0 > 1 }` resolves to the wrong method
([issue #26](https://github.com/satishbabariya/rustyswift/issues/26)). Pass the closure with its
label instead: `xs.sorted(by: { $0 > $1 })`, `xs.first(where: { $0 > 1 })`. Calls without a label
(`map`, `filter`, `forEach`, `reduce`) are fine with trailing closures.

```swift
let xs = [3, 1, 2]
print(xs.sorted(by: { $0 > $1 }), xs.first(where: { $0 < 3 })!, xs.contains(where: { $0 == 2 }))
```

```output
[3, 2, 1] 1 true
```

## Function types and where closures live

| where a function type appears | Rust type | notes |
|---|---|---|
| a parameter `f: (A) -> B` | `impl Fn(A) -> B` | a generic parameter: no allocation, statically dispatched |
| a variable, constant, field, array element or enum payload | `Rc<dyn Fn(A) -> B>` | reference-counted; copying it shares the same closure |
| a return type `-> (A) -> B` | `impl FnMut(A) -> B` | the closure owns its captures (`move`) |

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

A named function can be passed to a function-typed parameter. A closure stored in a variable cannot
be passed directly yet ([issue #66](https://github.com/satishbabariya/rustyswift/issues/66)); wrap
it in a closure literal:

```swift
func apply(_ f: (Int) -> Int, _ x: Int) -> Int { f(x) }
func double(_ x: Int) -> Int { x * 2 }
let square: (Int) -> Int = { $0 * $0 }

print(apply(double, 5), apply({ square($0) }, 5))
```

```output
10 25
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
into itself. After that, they are gone from the enclosing scope, unless they are `Copyable`:

```swift,fail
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

`@escaping` is accepted and ignored: whether a closure escapes follows from where it is stored.

## Closures that change their captures

A closure that changes a captured variable is a Rust `FnMut`. Calling it changes the closure
itself, so it must be stored in a `var`:

```swift,fail
var count = 0
let increment = { count += 1 }
increment()
```

```error
cannot mutate `increment`: it is a `let` constant
change `let` to `var` to make it mutable
```

```swift
var count = 0
var increment = { count += 1 }
increment()
increment()
print(count)
```

```output
2
```

A returned closure owns its own copy of what it captured. There is no shared box: two counters made
by the same function are independent, and the closure's state is not visible to the code that
created it.

```swift
func makeCounter(start: Int) -> () -> Int {
    var count = start
    return {
        count += 1
        return count
    }
}

var a = makeCounter(start: 0)
var b = makeCounter(start: 10)
print(a(), a(), b(), a())
```

```output
1 2 11 3
```

Today the closure trait is chosen by position, not by use, so a returned closure is always
`FnMut` and must be stored in a `var` even when it does not change anything
([issue #40](https://github.com/satishbabariya/rustyswift/issues/40)):

```swift,fail
func makeGreeter(_ name: String) -> () -> String {
    return { "hi \(name)" }
}
let greet = makeGreeter("ann")
print(greet())
```

```error
cannot mutate `greet`: it is a `let` constant
```

## How this differs from Swift

- Swift closures are reference types that share captured variables through heap boxes; changes
  made by the closure are visible outside it, and the other way round. tswift closures own or
  borrow their captures as Rust closures do, and there is no shared box.
- A closure that mutates its captures must be stored in a `var`.
- An escaping closure moves the non-`Copyable` values it uses.
- Capture lists (`[weak self]`, `[x]`) are not supported; there are no classes to be weak to.
- Throwing closure literals and `rethrows` are not supported yet
  ([issue #47](https://github.com/satishbabariya/rustyswift/issues/47)).
- Closures over sequences of tuples cannot destructure the tuple in their parameter list yet
  (`zip(a, b).map { $0 + $1 }`; [issue #41](https://github.com/satishbabariya/rustyswift/issues/41)).

# Statements

## Expression and declaration statements

Any expression can be a statement. Declarations (`let`, `var`, `func`, `struct`, …) are statements
too. `_ = expr` evaluates an expression and discards its value.

An assignment evaluates as Swift's does: the target's subscript indices first, then the value, and
only then the write. So an index may read the collection it changes, and the value may call a
`mutating` method of `self`:

```swift
struct VM {
    var stack = [1, 2, 3]
    var memory = [0, 0]
    mutating func pop() -> Int { stack.removeLast() }
    mutating func step() {
        memory[0] = pop()
        memory[memory.count - 1] += pop()
    }
}
var vm = VM()
vm.step()
var counts = [[1, 2], [3]]
counts[counts.count - 1][0] += 10
print(vm.memory, vm.stack, counts)
```

```output
[3, 2] [1] [[1, 2], [13]]
```

## `if`

```swift
let temperature = 25
if temperature > 30 {
    print("hot")
} else if temperature > 20 {
    print("warm")
} else {
    print("cold")
}
```

```output
warm
```

The condition is a comma-separated list of Boolean expressions and optional bindings, all of which
must hold. `if let x = e` unwraps an optional, `if let x` is short for `if let x = x`, and
`if case P = e` tests a pattern. These are Rust let-chains underneath.

```swift
let input: Int? = 42
if let n = input, n > 10 {
    print("big \(n)")
}
if let input {
    print(input + 1)
}
enum Reply { case yes, no(reason: String) }
let r = Reply.no(reason: "busy")
if case .no(let why) = r {
    print("no, because \(why)")
}
```

```output
big 42
43
no, because busy
```

## `guard`

`guard condition else { … }` requires its `else` block to leave the scope (`return`, `break`,
`continue`, `throw`, or a call to a `Never` function). Names bound by `guard let` stay in scope
after the `guard`.

```swift
func parse(_ s: String) -> Int {
    guard let n = Int(s) else {
        return -1
    }
    guard n >= 0 else { return 0 }
    return n * 2
}
print(parse("21"), parse("x"), parse("-5"))
```

```output
42 -1 0
```

## `switch`

A `switch` compares a value against patterns, in order, and runs the first matching case. It must
be exhaustive; `default` matches anything. Cases do not fall through; there is no implicit `break`
to write. See [Patterns](patterns.md) for what can follow `case`.

```swift
func describe(_ n: Int) -> String {
    switch n {
    case 0:
        return "zero"
    case 1...9:
        return "small"
    case 10, 20, 30:
        return "round"
    case let x where x < 0:
        return "negative"
    default:
        return "large"
    }
}
print(describe(0), describe(5), describe(20), describe(-3), describe(42))
```

```output
zero small round negative large
```

A non-exhaustive `switch` is a compile-time error:

```swift,fail
enum Color { case red, green, blue }
let c = Color.red
switch c {
case .red: print("red")
case .green: print("green")
}
```

```error
non-exhaustive patterns: `Color.blue` not covered
```

`break` inside a case leaves the `switch`. `fallthrough`, as the last statement of a case,
continues with the next case's body (which may not bind names):

```swift
for n in [1, 2, 3] {
    switch n {
    case 1:
        print("one")
        fallthrough
    case 2:
        print("one or two")
    case 3:
        break
    default:
        print("other")
    }
}
```

```output
one
one or two
one or two
```

## `for`-`in`

`for x in sequence` runs the body for each element. A `where` clause skips elements, `for case`
matches a pattern and skips non-matching elements, and `_` ignores the element.

```swift
for i in 0..<3 {
    print("i = \(i)")
}
for i in stride(from: 10, to: 0, by: -4) {
    print(i, terminator: ",")
}
print()
for (i, name) in ["ann", "bob"].enumerated() {
    print(i, name)
}
for n in 1...10 where n % 4 == 0 {
    print("multiple of four: \(n)")
}
let values: [Int?] = [1, nil, 3]
for case let v? in values {
    print("value \(v)")
}
```

```output
i = 0
i = 1
i = 2
10,6,2,
0 ann
1 bob
multiple of four: 4
multiple of four: 8
value 1
value 3
```

`for x in xs` borrows `xs` when it is used after the loop, and consumes it at its last use. `for x
in borrow xs` or `for x in xs.iter()` always borrows it; see
[Values and ownership](ownership.md#loops). Iterating a `String` yields its `Character`s; see
[Strings](strings.md#iterating-over-characters).

## `while` and `repeat`-`while`

```swift
var n = 3
while n > 0 {
    n -= 1
}
var tries = 0
repeat {
    tries += 1
} while tries < 3
print(n, tries)

var stack = [1, 2, 3]
while let top = stack.popLast() {
    print(top, terminator: ",")
}
print()
```

```output
0 3
3,2,1,
```

## Labeled statements, `break` and `continue`

A loop or a `switch` can be labeled, and `break label` / `continue label` refer to it:

```swift
outer: for a in 0..<3 {
    for b in 0..<3 {
        if b == 2 { continue outer }
        if a == 2 { break outer }
        print("\(a)\(b)", terminator: ",")
    }
}
print()
```

```output
00,01,10,11,
```

## `return`

`return` leaves a function, with a value if it returns one. A function, closure or computed
property whose body is a single expression returns that expression implicitly.

## `defer`

A `defer` block runs when the enclosing scope exits, whichever way it exits (`return`, `break`,
`continue`, `throw`, or the end of the block). Several `defer` blocks run in reverse order.

```swift
func work() -> Int {
    defer { print("cleanup 1") }
    defer { print("cleanup 2") }
    print("working")
    return 42
}
print(work())
for i in 0..<2 {
    defer { print("end of iteration \(i)") }
    print("body \(i)")
}
```

```output
working
cleanup 2
cleanup 1
42
body 0
end of iteration 0
body 1
end of iteration 1
```

`return v` computes `v` before the deferred code runs. When a pending `defer` uses `v`, the
returned value is a copy, as in Swift: `defer { log.append("done") }; return log` returns the log
without `"done"`.

The deferred code is copied to each exit point at compile time. A trap (for example an overflow
or `fatalError`) does not run deferred blocks.

## `do`

`do { … }` opens a scope. With `catch` clauses it handles errors; see [Errors](errors.md).

```swift
do {
    let inner = "only visible here"
    print(inner)
}
```

```output
only visible here
```

## `throw`

`throw e` leaves a throwing function with an error. See [Errors](errors.md).

## Conditional compilation (`#if`)

`#if`, `#elseif`, `#else` and `#endif` include code only when a condition holds for the build,
as in Swift. A block goes around declarations (at the top level and in a type, extension or
protocol body), statements, the cases of a `switch`, and member accesses after an expression:

```swift
#if os(Linux) || os(macOS)
let separator = "/"
#elseif os(Windows)
let separator = "\\"
#else
let separator = "/"
#endif

struct Logger {
    var lines: [String] = []
    #if DEBUG
    mutating func trace(_ s: String) { lines.append(s) }
    #else
    mutating func trace(_ s: String) {}
    #endif
}

enum Level { case info, debug }

func label(_ l: Level) -> String {
    switch l {
    case .info:
        return "info"
    #if DEBUG
    case .debug:
        return "debug"
    #else
    case .debug:
        return ""
    #endif
    }
}

var log = Logger()
log.trace("start")
let sizes = ["b", "aa", "ccc"]
    #if DEBUG
    .sorted()
    #endif
    .map { $0.count }
print(separator, log.lines, label(.debug), sizes)
```

```output
/ ["start"] debug [2, 1, 3]
```

Only the first branch whose condition is true is compiled. The others must parse, but they are
not type-checked, so they can use names and types that do not exist on this build:

```swift
#if NOT_SET
let configuration = PlatformSpecificThing(path: undefinedPath)
#else
let configuration = "portable"
#endif
print(configuration)
```

```output
portable
```

A condition combines these with `!`, `&&`, `||` and parentheses:

| Condition | True when |
|---|---|
| `true`, `false` | always, never |
| `NAME` | the build sets the custom condition `NAME`: `-D NAME` on the command line (`rustyswiftc -D NAME`, `rustyswift build -D NAME`); `DEBUG` is set in every debug build (without `-O` or `--release`) |
| `os(Linux)` | the target's operating system: `macOS` (or `OSX`), `iOS`, `tvOS`, `watchOS`, `visionOS`, `Linux`, `Windows`, `Android`, `FreeBSD`, `OpenBSD`, `Haiku`, `Cygwin`, `WASI`, `none` |
| `arch(x86_64)` | the target's architecture: `x86_64`, `arm64`, `arm64_32`, `i386`, `arm`, `powerpc`, `powerpc64`, `powerpc64le`, `s390x`, `wasm32`, `riscv32`, `riscv64`, `avr` |
| `canImport(std.collections)` | the module can be imported: Rust's standard crates (`std`, `core`, `alloc`), `Swift`, a crate passed with `--extern` or found with `-L` (a package's dependencies, `--deps` crates), a RustySwift library |
| `targetEnvironment(simulator)` | the target is an Apple simulator (`macCatalyst`: Mac Catalyst) |
| `compiler(>=6.0)`, `swift(<6)` | the compiler version (6.0) or the language version (5.10, Swift 5 mode) compares so; `>=` or `<` |
| `hasAttribute(discardableResult)` | RustySwift accepts the Swift attribute |
| `hasFeature(Name)` | never: there are no upcoming-feature flags |
| `_endian(little)`, `_pointerBitWidth(_64)`, `_runtime(_Native)`, `_hasAtomicBitWidth(_64)` | the target's byte order, pointer width, runtime, atomics |

The target is the one being compiled for (`--target`, else the host). An unknown name in
`os(…)`, `arch(…)` or `targetEnvironment(…)` is a warning and false. A library's interface
(`.rustyswiftmodule`) holds the declarations the library was compiled with, without its `#if`
blocks.

Each directive is on a line of its own. Swift's errors for a malformed block:

```swift,fail
#if os(Linux) && DEBUG == true
let a = 1
#else
let a = 2
#elseif FAST
let a = 3
#endif
```

```error
expected '&&' or '||' expression
further conditions after #else are unreachable
```

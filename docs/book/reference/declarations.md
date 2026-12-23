# Declarations

A RustySwift file is a list of declarations and statements. The top-level statements form the
program's `main` function, in order. Declarations (functions, types, extensions, protocols, type
aliases) can appear anywhere at the top level, before or after the code that uses them.

## Constants and variables

`let` declares a constant and `var` a variable. The type annotation is optional when there is an
initial value.

```swift
let name = "rustyswift"
var count: Int = 0
count += 1
let pi: Double = 3.14159
print(name, count, pi)
```

```output
rustyswift 1 3.14159
```

An optional `var` with no initial value starts as `nil`, as in Swift:

```swift
var lastError: String?
for attempt in 1...3 where attempt < 3 {
    lastError = "attempt \(attempt) failed"
}
print(lastError ?? "no error")
```

```output
attempt 2 failed
```

A `let` cannot be assigned again and its value cannot be changed through a `mutating` method:

```swift,fail
let xs = [1, 2]
xs.append(3)
```

```error
cannot mutate `xs`: it is a `let` constant
change `let` to `var` to make it mutable
```

**Top-level variables are globals.** As in a Swift script, every function, method and closure
can read and write a top-level `let` or `var`. Each use reads the value at that moment, so a
function sees what top-level code (or another function) last stored.

```swift
var calls = 0
var cache: [Int: Int] = [:]
let greeting = String(repeating: "hi ", count: 2)

func fib(_ n: Int) -> Int {
    calls += 1
    if let v = cache[n] { return v }
    let v = n < 2 ? n : fib(n - 1) + fib(n - 2)
    cache[n] = v
    return v
}

print(greeting, fib(20), calls)
calls = 0
print(fib(21), calls)
```

```output
hi hi  6765 39
10946 3
```

The rules follow Swift's `main.swift`:

- A global of `main.swift` (or of a one-file program) is initialized when its declaration runs,
  in source order. A function, or a top-level statement above the declaration, that uses it
  before that traps with "global variable 'x' used before its declaration ran" (Swift reads
  zeroed memory there). A `let` whose initializer is a constant expression is its value
  wherever it is used.
- A global declared in another file of the module, or in a library, is initialized the first
  time it is used, once.
- Accesses are checked at run time, as for class properties. A read copies the value out at
  once, so `counter = counter + bump()` is fine even when `bump()` changes `counter`. A
  modification (`+=`, a `mutating` call, an `&counter` argument) lasts for the whole operation,
  and using the global inside it traps:

```swift,trap
var total = 1
func addTotal(_ x: inout Int) { x += total }
addTotal(&total)
```

```trap
Simultaneous accesses to total, but modification requires exclusive access
```

- Globals belong to the main thread. Another thread that uses one traps ("used from a thread
  other than the main thread"); Swift 6 rejects that at compile time.
- A global is never destroyed when the program ends, as in Swift: a class object held in one
  does not run its `deinit` at exit. Assigning a new value destroys the old one at once.
- A global cannot be consumed (`consume counter` is an error), as in Swift.

A top-level `let` whose value is built only from literals, operators, structs' memberwise
initializers, enum cases and other such `let`s costs nothing: it is evaluated where it is used,
like a constant. A top-level variable that no declaration uses stays a local of the program's
entry point.

Two files of a module can each declare a `private` global with the same name; each file uses its
own. A library's `public` globals, and the `public static var`s of its public types, are visible
to its clients: they use the library's own variable.

## Functions

A function has a name, parameters with optional argument labels, and an optional return type.
A function whose body is a single expression returns it without `return`.

```swift
func add(_ a: Int, _ b: Int) -> Int {
    return a + b
}

func greet(person name: String, from city: String = "Zurich") -> String {
    "Hi \(name) from \(city)"
}

print(add(2, 3))
print(greet(person: "Ada"))
print(greet(person: "Linus", from: "Helsinki"))
```

```output
5
Hi Ada from Zurich
Hi Linus from Helsinki
```

- **Argument labels** work as in Swift: the label is the first name, `_` means no label, and a
  single name is both label and parameter name. Labels are part of the function's name (`greet(person:from:)`).
- **Default values** for parameters are supported.
- **Parameter conventions**: owned (default), `borrowing`, `consuming` and `inout`; see
  [Values and ownership](ownership.md).
- **Variadic parameters** `xs: Int...` are an `[Int]` inside the function.
- **Nested functions** are allowed. A nested function cannot capture the enclosing function's
  locals; use a closure for that.
- A function that never returns has the return type `Never`.

```swift
func sum(_ xs: Int...) -> Int {
    var total = 0
    for x in xs { total += x }
    return total
}

func outer() -> Int {
    func helper(_ x: Int) -> Int { x * 10 }
    return helper(4)
}

func fail(_ message: String) -> Never {
    fatalError(message)
}

print(sum(), sum(1, 2, 3), outer())
```

```output
0 6 40
```

A nested function that uses the enclosing function's locals is lowered to a closure, so it
captures them as a closure does (see [Closures](closures.md)), and may change a `var` it uses:

```swift
func outer() -> Int {
    let k = 3
    var calls = 0
    func helper(_ x: Int) -> Int {
        calls += 1
        return x * k
    }
    let r = helper(4) + helper(1)
    return r + calls
}
print(outer())
```

```output
17
```

A nested function that is generic, calls itself, has an `inout` or variadic parameter, or has a
default argument stays a plain Rust function, which cannot capture: give it the values it needs
as parameters.

**Overloading.** Two functions may share a base name when their argument labels differ
(`move(to:)` and `move(by:)`), or when only their parameter types differ. A call then picks the
overload whose parameter types its arguments match, preferring an exact match (`3` is an `Int`)
over a conversion (`3` as a `Double`, a value wrapped in an optional):

```swift
func describe(_ x: Int) -> String { "int \(x)" }
func describe(_ x: String) -> String { "string \(x)" }
func describe(_ x: [Int]) -> String { "\(x.count) ints" }

enum Block { case text(String), rule }

struct Page {
    var lines: [String] = []
    mutating func add(_ b: Block) {
        switch b {
        case .text(let s): lines.append(s)
        case .rule: lines.append("---")
        }
    }
    mutating func add(_ bs: [Block]) {
        for b in bs { add(b) }
    }
}

print(describe(3), describe("hi"), describe([1, 2]))
var page = Page()
page.add(.text("title"))
page.add([.rule, .text("body")])
print(page.lines)
```

```output
int 3 string hi 2 ints
["title", "---", "body"]
```

Each overload gets its own Rust name, and the choice is made from the argument types the compiler
can see, so a few overload sets still need different labels: generic functions, functions with a
default or variadic parameter, `public` functions (a library's Rust names come from labels), and
methods named like a protocol requirement. When no overload matches, or two match equally well,
the call is an error, as in Swift:

```swift,fail
func scale(_ x: Int8) -> Int8 { x * 2 }
func scale(_ x: Int16) -> Int16 { x * 2 }
print(scale(3))
```

```error
ambiguous use of `scale(_:)`
```

Functions, methods and static methods may also differ only in their result type. The call's
context then picks one: a type annotation, the type of the parameter it is passed to, an `as`
coercion, or the result type a `return` gives it:

```swift
func value() -> Int { 42 }
func value() -> String { "forty-two" }

struct Reading {
    var celsius: Double
    func shown() -> String { "\(celsius)°C" }
    func shown() -> Double { celsius * 9 / 5 + 32 }
}

func twice(_ n: Int) -> Int { n * 2 }

let n: Int = value()
let r = Reading(celsius: 20)
let f: Double = r.shown()
print(n, value() as String, twice(value()), r.shown() as String, f)
```

```output
42 forty-two 84 20.0°C 68.0
```

An operator's other operand is such a context too, as in Swift: `value() + 1` takes the overload
whose result works with the literal's default type (`Int` for `1`, then `Double`), and
`value() * rate` the one of `rate`'s type.

```swift
func value() -> Int { 42 }
func value() -> Double { 0.5 }
func value() -> String { "forty-two" }
let rate = 2.0
print(value() + 1, value() + 1.5, value() * rate, value() + "!")
```

```output
43 2.0 1.0 forty-two!
```

Without any context the call is ambiguous, as in Swift (`let x = value()`):

```swift,fail
func value() -> Int { 42 }
func value() -> String { "forty-two" }
let x = value()
```

```error
ambiguous use of 'value()'
```

## Structs

A struct has stored properties, computed properties, methods, initializers, static members and
subscripts. A stored property with a default value needs no type annotation when its type follows
from the value (`var best = Int.min`, `var stats = Stats()`, `var memory = [Int](repeating: 0,
count: 3)`); when it does not (a call into a Rust crate, for instance), the compiler asks for one.

```swift
struct Temperature {
    var celsius: Double
    static let boilingPoint = 100.0

    var fahrenheit: Double { celsius * 9.0 / 5.0 + 32.0 }

    init(celsius: Double) {
        self.celsius = celsius
    }

    init(fahrenheit f: Double) {
        celsius = (f - 32.0) * 5.0 / 9.0
    }

    static func boiling() -> Temperature {
        Temperature(celsius: Temperature.boilingPoint)
    }

    mutating func warm(by d: Double) {
        celsius += d
    }
}

var t = Temperature(fahrenheit: 212.0)
print(t.celsius, Temperature.boiling().fahrenheit)
t.warm(by: 5.0)
print(t.celsius)
```

```output
100.0 212.0
105.0
```

### Initializers

A struct without an `init` gets a **memberwise initializer** with one labeled argument per
stored property, in order. Properties with a default value can be left out. Declaring an `init`
in the struct's body replaces the memberwise one; an `init` declared in an extension keeps it, as
in Swift:

```swift
struct Temp { var celsius: Double }
extension Temp {
    init(fahrenheit: Double) { celsius = (fahrenheit - 32.0) * 5.0 / 9.0 }
}
print(Temp(celsius: 20.0).celsius, Temp(fahrenheit: 212.0).celsius)
```

```output
20.0 100.0
```

A **failable initializer** `init?` returns an optional and can `return nil`:

```swift
struct Counter {
    var count: Int = 0
    let label: String
}

struct Even {
    let value: Int
    init?(_ n: Int) {
        if n % 2 != 0 { return nil }
        value = n
    }
}

let c = Counter(label: "clicks")
print(c.count, c.label)
print(Even(4)!.value, Even(3) == nil)
```

```output
0 clicks
4 true
```

An initializer can delegate to another with `self.init(...)`, or assign the whole value with
`self = ...`. Enums can declare initializers too; they must assign `self`:

```swift
struct Temp {
    var celsius: Int
    init(celsius: Int) { self.celsius = celsius }
    init(fahrenheit: Int) { self.init(celsius: (fahrenheit - 32) * 5 / 9) }
}

enum Light {
    case on, off
    init(_ flag: Bool) { self = flag ? .on : .off }
}

print(Temp(fahrenheit: 212).celsius, Light(true))
```

```output
100 on
```

### Computed properties, setters and observers

A computed property has a getter and an optional setter. A stored property can have `willSet`
and `didSet` observers, which see `newValue` and `oldValue`, in a struct or a class. As in Swift,
observers do not run in the type's own initializers, and assigning the property inside its own
observer stores the value without running them again.

```swift
struct Account {
    var log: [String] = []
    var balance: Int = 0 {
        willSet { log.append("will set \(newValue)") }
        didSet {
            if balance < 0 { balance = 0 }
            log.append("was \(oldValue), now \(balance)")
        }
    }
}

struct Temperature {
    var celsius: Double = 0.0
    var fahrenheit: Double {
        get { celsius * 9.0 / 5.0 + 32.0 }
        set { celsius = (newValue - 32.0) * 5.0 / 9.0 }
    }
}

var a = Account()
a.balance = 10
a.balance = -3
for line in a.log { print(line) }

var t = Temperature()
t.fahrenheit = 212.0
print(t.celsius)
```

```output
will set 10
was 0, now 10
will set -3
was 10, now 0
100.0
```

Changing part of such a property in place (`a.items.append(x)`, `a.items[i] = v`,
`a.items[i].count += 1`, or passing `&a.items` to an `inout` parameter) reads the property,
changes the copy, and writes it back through the setter, as Swift does. The observers run once
for the whole change. Arguments and indices are evaluated before the getter runs. These are
errors for now:
- changing a property through an optional chain (`a.items?.append(x)`);
- two `inout` arguments inside the same property (`swap(&a.items[0], &a.items[1])`). Swift
  rejects this too, as overlapping accesses.

```swift
struct Playlist {
    var songs: [String] = [] {
        didSet { print("now \(songs.count) songs") }
    }
}

var p = Playlist()
p.songs.append("intro")
p.songs[0] += " (live)"
print(p.songs)
```

```output
now 1 songs
now 1 songs
["intro (live)"]
```

### Static members

`static func`, `static let` and `static var` are supported. A `static let` can hold any value; one
that needs a call or an allocation (a `String`, a struct) is initialized lazily, the first time it
is read, as in Swift.

A `static var` is a global variable that belongs to the type. It is initialized the first time it
is used, as in Swift, and follows the rules of top-level variables (above):
its accesses are checked at run time, and it belongs to the main thread. Inside the type,
`count`, `Self.count` and `Stats.count` all name it.

```swift
struct Point {
    var x: Int
    var y: Int
}
struct Config {
    static let name = "app"
    static let origin = Point(x: 0, y: 0)
    static let retries = 3
}
print(Config.name, Config.origin.x, Config.retries)
```

```output
app 0 3
```

```swift
struct Stats {
    static var calls = 0
    static var log: [String] = []
    static func record(_ s: String) {
        calls += 1
        log.append(s)
    }
}
Stats.record("a")
Stats.record("b")
Stats.calls += 10
print(Stats.calls, Stats.log)
```

```output
12 ["a", "b"]
```

A generic type cannot have a `static var`, as in Swift: "static stored properties not supported in
generic types".

An implicit member expression (`.origin`, `.at(5)`) names a static property or static method of
the type the context expects, for structs as well as enums.

### Property wrappers

A struct or class marked `@propertyWrapper` with a `wrappedValue` property is a property wrapper.
Writing it as an attribute on a variable, `@Clamped(0...10) var level = 5`, stores a `Clamped`
made by `Clamped(wrappedValue: 5, 0...10)`, as in Swift: the attribute's arguments follow the
initial value. The variable reads and writes the wrapper's `wrappedValue`, so `level += 20`,
`level.append(x)` and `&level` go through its getter and setter; `$level` is the wrapper's
`projectedValue`, if it has one; `_level` is the wrapper itself.

A wrapper can be used on a stored property of a struct or class, a `static var`, a local
variable (in a function, method, initializer or closure) and a global variable:

```swift
@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>
    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
    var projectedValue: ClosedRange<Int> { range }
}

struct Thermostat {
    @Clamped(10...30) var target: Int = 20
}

enum Audio {
    @Clamped(0...11) static var volume = 5
}

func addTen(_ n: inout Int) { n += 10 }

var t = Thermostat(target: 25)
t.target += 10
print(t.target, t.$target)

Audio.volume += 4
addTen(&Audio.volume)
print(Audio.volume, Audio.$volume)

func score(_ moves: [Int]) -> Int {
    @Clamped(0...100) var points = 50
    for m in moves {
        points += m
    }
    return points
}
print(score([30, 40]), score([-80]))
```

```output
30 10...30
11 0...11
100 0
```

- **Initial values.** A wrapper is made with `init(wrappedValue:)` and the attribute's arguments
  (`init(wrappedValue:_:)` above) when the variable has an initial value. Without one, a wrapper
  with an initializer that takes no value (`init()`, or one taking the attribute's arguments) is
  made with it; otherwise the first assignment makes it (`@Box var total: Int` and then
  `total = 1`, in a local), or the type's initializer does (`self.target = 25` in `init`; a
  struct's memberwise initializer takes `target: Int`).
- **Generic wrappers.** A wrapper with one generic parameter, `struct Logged<Value>`, gets the
  variable's type as its argument: `@Logged var names: [String]` stores a `Logged<[String]>`. A
  local's type can be left to inference: `@Logged var count = 0`.
- **Composition.** `@A @B var x: Int` stores an `A<B<Int>>`, made by
  `A(wrappedValue: B(wrappedValue: v))`; `x` is the inner wrapper's wrapped value, and `$x` is the
  outer wrapper's projected value.
- **Captures.** A closure that uses a wrapped local captures its storage, as in Swift: the
  closure and the function see the same wrapper.
- **Statics and globals.** A wrapped `static var` is initialized the first time it is used, like
  any static, and a wrapped global follows the rules of globals (above): one of `main.swift` is
  initialized when its declaration runs; its accesses are checked; it belongs to the main thread.
  Inside the type, `volume`, `Self.volume` and `Audio.volume` all name a wrapped static; a
  subclass names its class's statics too. Swift does not allow wrappers on global variables yet
  ("property wrappers are not yet supported in top-level code"); RustySwift does.

```swift
@propertyWrapper
struct Logged<Value> {
    private var stored: Value
    private(set) var projectedValue: [String] = []
    init(wrappedValue: Value) { stored = wrappedValue }
    var wrappedValue: Value {
        get { stored }
        set {
            projectedValue.append("\(stored) -> \(newValue)")
            stored = newValue
        }
    }
}

@propertyWrapper
struct Uppercased {
    private var text = ""
    init(wrappedValue: String) { self.wrappedValue = wrappedValue }
    var wrappedValue: String {
        get { text }
        set { text = newValue.uppercased() }
    }
}

@Logged var visits = 0

func visit() { visits += 1 }

func counter() -> () -> Int {
    @Logged var n = 0
    return {
        n += 1
        return n
    }
}

visit()
visit()
print(visits, $visits)

let next = counter()
print(next(), next(), next())

func greeting() -> String {
    @Logged @Uppercased var word = "hi"
    word += " there"
    return "\(word) \($word.count)"
}
print(greeting())

func total(_ fast: Bool) -> Int {
    @Logged var total: Int
    if fast { total = 1 } else { total = 2 }
    total *= 10
    return total
}
print(total(true), total(false))
```

```output
2 ["0 -> 1", "1 -> 2"]
1 2 3
HI THERE 1
10 20
```

A wrapper is an error on a `let`, a computed property, a `lazy var`, a tuple pattern and a
protocol requirement, as in Swift; so is a wrapper type without a non-static `wrappedValue`, and
an attribute whose arguments no initializer takes:

```swift,fail
@propertyWrapper
struct Box<T> {
    var wrappedValue: T
}
func f() {
    @Box let fixed = 1
    print(fixed)
}
```

```error
property wrapper can only be applied to a 'var'
```

Not supported yet: `willSet`/`didSet` on a wrapped variable, a capture list that names a wrapped
local (`{ [count] in … }`; use `count` in the closure, or copy it to a `let` first), and wrappers
with more than one generic parameter.

### Result builders

A type marked `@resultBuilder` with static `build…` methods is a result builder (SE-0289). Marking
a function parameter with it, `@HTMLBuilder _ content: () -> [Node]`, makes each closure passed
for that parameter (a trailing closure too) a list of statements whose values the builder
combines; marking a function, a method or a computed property with it does the same for its body.
The closure or body is rewritten before it is compiled, as Swift does:

- each expression is passed to `buildExpression` (when the builder has one), and the block's
  values are combined by `buildBlock` (variadic or one overload per count), or pairwise by
  `buildPartialBlock(first:)` and `buildPartialBlock(accumulated:next:)` when the builder has
  both (SE-0348); `buildFinalResult`, if there is one, finishes the outermost block;
- `if` without `else` uses `buildOptional`; `if`/`else`, `else if` chains and `switch` use
  `buildEither(first:)` and `buildEither(second:)`; `for … in` uses `buildArray`; `do { }`
  is a nested block;
- `let` and `var` declarations are allowed and are not part of the result.

```swift
indirect enum Node {
    case text(String)
    case element(String, [Node])
    var html: String {
        switch self {
        case .text(let s): return s
        case .element(let tag, let children):
            return "<\(tag)>" + children.map { $0.html }.joined() + "</\(tag)>"
        }
    }
}

@resultBuilder
struct HTMLBuilder {
    static func buildBlock(_ parts: [Node]...) -> [Node] { parts.flatMap { $0 } }
    static func buildExpression(_ s: String) -> [Node] { [.text(s)] }
    static func buildExpression(_ n: Node) -> [Node] { [n] }
    static func buildExpression(_ ns: [Node]) -> [Node] { ns }
    static func buildOptional(_ c: [Node]?) -> [Node] { c ?? [] }
    static func buildEither(first c: [Node]) -> [Node] { c }
    static func buildEither(second c: [Node]) -> [Node] { c }
    static func buildArray(_ c: [[Node]]) -> [Node] { c.flatMap { $0 } }
}

func tag(_ name: String, @HTMLBuilder _ content: () -> [Node]) -> Node {
    .element(name, content())
}

@HTMLBuilder
func list(_ items: [String], title: String?) -> [Node] {
    if let t = title {
        tag("h2") { t }
    }
    for item in items {
        let upper = item.uppercased()
        tag("li") { upper }
    }
    if items.isEmpty {
        "empty"
    } else {
        "\(items.count) items"
    }
}

let page = tag("div") {
    "Shopping"
    list(["tea", "milk"], title: nil)
}
print(page.html)
```

```output
<div>Shopping<li>TEA</li><li>MILK</li>2 items</div>
```

A protocol requirement can be marked with a builder; a conforming type's implementation of it
gets the builder too (`protocol View { @ViewBuilder var body: Content { get } }`). A builder can
be generic (`@ArrayBuilder<Int>`; `func make<T>(@ArrayBuilder<T> _ f: () -> [T])` lets the call
choose `T`), and its methods can return a different type for each number of components, like
SwiftUI's view builder.

An explicit `return` in the body turns the builder off (with a warning on a marked function). A
statement the builder cannot rewrite is Swift's error:

```swift,fail
@resultBuilder
struct Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
func lines(@Lines _ make: () -> [String]) -> [String] { make() }
let n = 3
print(lines {
    "first"
    if n > 2 {
        "big"
    }
})
```

```error
closure containing control flow statement cannot be used with result builder 'Lines'
add 'buildOptional(_:)' to the result builder 'Lines' to add support for 'if' statements without an 'else'
```

`guard`, loops other than `for … in`, `break`, `continue`, `defer` and `do`/`catch` are not
allowed in a builder body, nor are local functions and types. Which closures get a builder is
decided from the callee's name and argument labels (see
[Differences from Swift](../differences-from-swift.md#result-builders-are-found-by-name)).

### Option sets

A struct that conforms to `OptionSet` stores its bits in `rawValue`; its options are `static let`s.
It gets Swift's set algebra (`contains`, `insert`, `remove`, `union`, `intersection`,
`subtracting`, `formUnion`, `isSubset(of:)`, …), and an array literal of options is their union.
An option set is `Copy`, `Equatable` and `Hashable`.

```swift
struct Permissions: OptionSet {
    let rawValue: Int
    static let read = Permissions(rawValue: 1)
    static let write = Permissions(rawValue: 2)
    static let execute = Permissions(rawValue: 4)
}
var p: Permissions = [.read]
p.insert(.write)
print(p.rawValue, p.contains(.read), p.contains(.execute))
p.formUnion([.execute])
p.remove(.read)
print(p, p == [.write, .execute], p.isSubset(of: [.read, .write, .execute]))
```

```output
3 true false
Permissions(rawValue: 6) true true
```

### Subscripts

```swift
struct Grid {
    let cols: Int
    var cells: [Int]

    subscript(row: Int, col: Int) -> Int {
        get { cells[row * cols + col] }
        set { cells[row * cols + col] = newValue }
    }
}

var g = Grid(cols: 2, cells: [0, 0, 0, 0])
g[1, 0] = 5
g[1, 0] += 1
print(g[1, 0], g.cells)
```

```output
6 [0, 0, 6, 0]
```

A subscript getter returns a copy, so a `mutating` method cannot be called through a user-defined
subscript (`g[0].append(x)`); it works through `Array` and `Dictionary` subscripts.

A subscript can be generic and can label its indices. A class can declare subscripts too:

```swift
struct Store {
    var data: [String: Int] = [:]
    subscript<T>(pair x: T) -> [T] { [copy x, x] }
    subscript(key k: String) -> Int {
        get { data[k] ?? 0 }
        set { data[k] = newValue }
    }
}
var s = Store()
s[key: "a"] += 2
print(s[pair: "x"], s[key: "a"])

final class Board {
    var cells = [0, 0, 0, 0]
    subscript(r: Int, c: Int) -> Int {
        get { cells[r * 2 + c] }
        set { cells[r * 2 + c] = newValue }
    }
}
let b = Board()
b[1, 1] = 4
print(b[1, 1], b.cells)
```

```output
["x", "x"] 2
4 [0, 0, 0, 4]
```

### `callAsFunction`

A value whose type declares `callAsFunction` methods can be called like a function; `f(x)` is
`f.callAsFunction(x)`, with the same argument labels.

```swift
struct Line {
    let m: Int
    let b: Int
    func callAsFunction(_ x: Int) -> Int { m * x + b }
    func callAsFunction(at xs: [Int]) -> [Int] { xs.map { m * $0 + b } }
}
let f = Line(m: 2, b: 1)
print(f(3), f(at: [0, 1]), Line(m: 1, b: 0)(7))
```

```output
7 [1, 3] 7
```

### Operator functions

A type can implement the standard operators with `static func`. `==` and `<` replace the derived
`Equatable` and `Comparable` comparisons, and `!=`, `>`, `<=` and `>=` follow from them.

```swift
struct Vec2: Equatable {
    var x: Double
    var y: Double

    static func + (lhs: Vec2, rhs: Vec2) -> Vec2 { Vec2(x: lhs.x + rhs.x, y: lhs.y + rhs.y) }
    static prefix func - (v: Vec2) -> Vec2 { Vec2(x: -v.x, y: -v.y) }
    static func += (lhs: inout Vec2, rhs: Vec2) { lhs = lhs + rhs }
}

struct Version: Comparable {
    let major: Int
    let minor: Int
    static func < (lhs: Version, rhs: Version) -> Bool {
        if lhs.major != rhs.major { return lhs.major < rhs.major }
        return lhs.minor < rhs.minor
    }
}

var a = Vec2(x: 1, y: 2)
let b = Vec2(x: 3, y: 4)
a += b
let c = -a
print(c.x, c.y, a == b)
print(Version(major: 1, minor: 2) < Version(major: 1, minor: 10))
```

```output
-4.0 -6.0 false
true
```

An operator can be overloaded by operand types, as in Swift. Each overload becomes its own Rust
operator impl (`Mul<i64> for V`, `Mul<V> for i64`, `Mul<V> for V`):

```swift
struct V {
    var x: Int
    var y: Int
    static func * (v: V, k: Int) -> V { V(x: v.x * k, y: v.y * k) }
    static func * (k: Int, v: V) -> V { V(x: v.x * k, y: v.y * k) }
    static func * (a: V, b: V) -> Int { a.x * b.x + a.y * b.y }
}
let v = V(x: 1, y: 2)
print((v * 3).x, (2 * v).y, v * V(x: 3, y: 4), [copy v, v].map { $0 * $0 })
```

```output
3 4 11 [5, 5]
```

New operators (`infix operator <>`) and postfix operators cannot be declared.

## Enums

An enum has cases, optionally with associated values (labeled or not) or raw values, and can have
methods, computed properties and static members.

```swift
enum Planet: Int, CaseIterable {
    case mercury = 1, venus, earth
}

enum Suit: String {
    case hearts, spades
}

enum Shape {
    case circle(radius: Double)
    case rect(Double, Double)
    case dot

    func area() -> Double {
        switch self {
        case .circle(let r): return 3.0 * r * r
        case .rect(let w, let h): return w * h
        case .dot: return 0.0
        }
    }
}

print(Planet.earth.rawValue, Planet.allCases.count, Planet(rawValue: 2)! == .venus)
print(Suit.spades.rawValue)
print(Shape.circle(radius: 1.0).area(), Shape.rect(2.0, 3.0).area())
```

```output
3 3 true
spades
3.0 6.0
```

- An enum without associated values is `Equatable`, `Hashable` and `Copyable` automatically.
- `CaseIterable` provides `allCases`.
- A raw-value enum has `rawValue` and a failable `init(rawValue:)`.
- `indirect case` (or `indirect enum`) allows recursive payloads. A payload that could hold the
  enum is stored in a shared `Rc`, so copying a tree is cheap; bindings are still copies.

```swift
indirect enum Expr {
    case num(Int)
    case add(Expr, Expr)
    case neg(Expr)
}

func eval(_ e: Expr) -> Int {
    switch e {
    case .num(let n): return n
    case .add(let a, let b): return eval(a) + eval(b)
    case .neg(let x): return -eval(x)
    }
}

print(eval(.add(.num(2), .neg(.num(3)))))
```

```output
-1
```

Patterns can look inside recursive payloads, as in Swift:

```swift
indirect enum Expr {
    case num(Int)
    case neg(Expr)
}

func simplify(_ e: Expr) -> Expr {
    if case .neg(.neg(let inner)) = e { return simplify(inner) }
    return e
}

if case .num(let n) = simplify(.neg(.neg(.num(4)))) { print(n) }
```

```output
4
```

Inside a method, `self` is the value itself: it can be compared, copied, and, in a `mutating`
method, replaced:

```swift
enum Light {
    case on, off

    mutating func toggle() {
        self = self == .on ? .off : .on
    }
}

var light = Light.on
light.toggle()
print(light)
```

```output
off
```

## Protocols and extensions

`protocol` declares a Rust trait, and `extension` adds methods, computed properties, conformances
and initializers to a type, including built-in types like `Int` and `String`. See
[Generics and protocols](generics-and-protocols.md).

```swift
extension Int {
    func squared() -> Int { self * self }
    var isEven: Bool { self % 2 == 0 }
}

print(7.squared(), 10.isEven)
```

```output
49 true
```

## Type aliases

```swift
typealias AccountID = Int
typealias Ledger = [AccountID: Int]

var ledger: Ledger = [:]
ledger[7] = 100
print(ledger)
```

```output
[7: 100]
```

## Attributes and modifiers

- `@derive(Trait, …)` adds Rust derives to a struct or enum: `@derive(Debug, Clone, PartialOrd, Ord)`.
- Other attributes that are not Swift's own pass through to Rust: `@serde(rename: "id")` is
  `#[serde(rename = "id")]`. Swift attributes without a Rust meaning (`@discardableResult`,
  `@available`, `@objc`, …) are accepted and ignored. See
  [Rust interop](rust-interop.md#attributes).
- `public`, `internal` (the default), `fileprivate` and `private` control what other files and
  other modules see, and `private` members are visible only in their type's declaration and its
  extensions in the same file; see [Modules, access control and packages](modules.md#access-control).
  `private(set)` is accepted and does not restrict the setter.
- `final`, `convenience`, `override`, `required`, `weak` and `unowned` are for classes; see
  [Classes](classes.md).
- `@propertyWrapper` declares a property wrapper; `@Name(…)` on a variable wraps it (see
  [Property wrappers](#property-wrappers)).
- `@resultBuilder` declares a result builder; `@Name` on a parameter, a function or a computed
  property applies it (see [Result builders](#result-builders)).
- `lazy var` is a stored property of a struct or class computed by its initializer when it is
  first read (the initializer can use `self`). Its type is the annotation, or the type of an
  integer, floating-point, string or Boolean literal, or of an initializer call
  (`lazy var cache = Cache()`); any other initializer needs an annotation
  (`lazy var xs: [Int] = [1, 2]`). A struct's lazy property can also be read through a `let`,
  unlike in Swift. A local variable cannot be `lazy`.
- `open` is the access level above `public`, for a class that other modules can subclass and
  for the members they can override; see [Classes](classes.md#open-and-other-modules).
- `import` brings a Rust crate's names into scope (`import serde`, `import serde_json.to_string`);
  see [Rust interop](rust-interop.md#using-rust-crates). An `import` of anything that is not a
  crate passed to the compiler, such as `import Foundation`, is accepted and ignored.

```swift
struct Report {
    let rows: [Int]
    lazy var total: Int = rows.reduce(0, +)
}
var r = Report(rows: [1, 2, 3])
print(r)
print(r.total, r)
```

```output
Report(rows: [1, 2, 3], $__lazy_storage_$_total: nil)
6 Report(rows: [1, 2, 3], $__lazy_storage_$_total: Optional(6))
```

## Classes

`class` declares a reference type with stored properties, initializers (designated,
`convenience`, failable), methods and `deinit`, and a superclass (`class Dog: Animal`). See
[Classes](classes.md).

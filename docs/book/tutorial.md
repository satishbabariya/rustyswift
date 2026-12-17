# Tutorial

This chapter has two guided tours of the same language. Read the one that matches the language
you already know:

- [Part 1: RustySwift for Swift developers](#part-1-rustyswift-for-swift-developers). The syntax will look
  familiar. The tour concentrates on where the behaviour is different: values move, and borrowing
  is explicit.
- [Part 2: RustySwift for Rust developers](#part-2-rustyswift-for-rust-developers). The semantics will be
  familiar. The tour shows the Swift spelling of things you already know, and the few places where
  RustySwift adds behaviour of its own.

Every program on this page is compiled and run by the doc tests (`tests/docs/run.sh`), and the
output shown under it is what it prints.

To follow along, build the compiler from a checkout and run a file:

```console
$ cargo build -p rustyswiftc -p rustyswift
$ target/debug/rustyswift run hello.swift
```

---

## Part 1: RustySwift for Swift developers

### Hello, world

A RustySwift program is one `.swift` file. As in a Swift script, the top-level statements are the
program's entry point.

```swift
let name = "world"
print("Hello, \(name)!")
```

```output
Hello, world!
```

`let`, `var`, string interpolation, `print`, type inference, and functions with argument labels
all work the way you expect:

```swift
func greet(_ person: String, from city: String = "Zurich") -> String {
    "Hi \(person) from \(city)"
}

var visits = 0
visits += 1
print(greet("Ada"), visits)
print(greet("Linus", from: "Helsinki"))
```

```output
Hi Ada from Zurich 1
Hi Linus from Helsinki
```

Top-level variables are globals, so functions can use them:

```swift
var calls = 0
func record() { calls += 1 }
record()
record()
print(calls)
```

```output
2
```

### Structs and methods

Structs, stored and computed properties, `mutating` methods, and memberwise initializers are all
here:

```swift
struct Point {
    var x: Int
    var y: Int

    var isOrigin: Bool { x == 0 && y == 0 }

    mutating func move(dx: Int, dy: Int) {
        x += dx
        y += dy
    }
}

var p = Point(x: 3, y: 4)
p.move(dx: -3, dy: -4)
print(p.x, p.y, p.isOrigin)
```

```output
0 0 true
```

### The big difference: a copy is a clone

In Swift, `let b = a` copies `a` lazily: the array's storage is shared, with a reference count,
and copied on the first write (copy-on-write). RustySwift has no garbage collector, no reference
counting and no copy-on-write. Each value has exactly one owner, as in Rust: that is what lets the
program be checked by Rust's borrow checker and compiled to the same code as the equivalent Rust
program.

So `let b = a` **moves** `a` when this is its last use, and **copies** it (a deep clone) when `a`
is used again. The program means what it means in Swift:

```swift
let a = ["x", "y"]
var b = a
b.append("z")
print(a, b)
```

```output
["x", "y"] ["x", "y", "z"]
```

A copy costs time proportional to the size of the value, so the compiler avoids them: a value is
moved at its last use, a function that only reads a parameter borrows it, and a loop borrows the
array it walks. To see the copies that remain, turn on the `implicit-copy` lint (`-W implicit-copy`
makes them warnings; the example uses `-D implicit-copy`, which makes them errors):

```swift,fail,lint
let a = ["x", "y"]
var b = a
b.append("z")
print(a, b)
```

```error
error: implicit copy of `a`
`a` is used again later, so it is copied here
help: write the copy explicitly: `copy a`
```

`copy a` is the explicit form of the copy, and silences the lint. With `--no-implicit-copies` the
compiler never copies on its own: a use after a move is an error, which suggests `copy a`.

Small values are still copied implicitly. `Int`, `Double`, `Bool`, `Character`, and any struct
or enum that conforms to `Copyable` (and contains only `Copyable` values) are copied on
assignment, as in Swift:

```swift
struct Size: Copyable {
    var width: Int
    var height: Int
}

let s = Size(width: 2, height: 3)
var t = s
t.width = 10
print(s.width, t.width)
```

```output
2 10
```

Enums without associated values are `Copyable` automatically.

### Passing values to functions

A parameter with no convention is borrowed when the function only reads it, and owned when the
function keeps it (stores it, returns it). The caller does not need to know: it copies an argument
only when the function keeps it and the caller uses the value again. `borrowing` and `consuming`
say it explicitly. When a function needs to change the caller's value, use `inout`, as in Swift.

```swift
struct Item {
    var name: String
    var price: Int
}

// Reads the array: it is borrowed, and the caller keeps it.
func total(_ items: [Item]) -> Int {
    var sum = 0
    for item in items {
        sum += item.price
    }
    return sum
}

// Changes the caller's array in place.
func addTax(_ items: inout [Item], percent: Int) {
    for i in 0..<items.count {
        items[i].price += items[i].price * percent / 100
    }
}

var cart = [Item(name: "tea", price: 300), Item(name: "cake", price: 450)]
print(total(cart))
addTax(&cart, percent: 10)
print(total(cart))
```

```output
750
825
```

The parameter conventions are:

| parameter | meaning | call site |
|---|---|---|
| `x: T` | owned or borrowed, as the function's body needs | `f(x)` |
| `x: consuming T` | the function takes ownership | `f(x)` (moves `x`, or copies it if it is used again) |
| `x: borrowing T` | the function reads `x`; the caller keeps it | `f(x)` or `f(borrow x)` |
| `x: inout T` | the function may change the caller's `x` | `f(&x)` |

### Loops borrow or consume

`for x in xs` borrows `xs` when `xs` is used after the loop (and the loop does not change it),
and takes it apart otherwise, at its last use:

```swift
let names = ["ann", "bob"]
for n in names {
    print("hello \(n)")
}
print(names.count)
```

```output
hello ann
hello bob
2
```

### Enums, switch and optionals

Enums with associated values, raw values, `switch` with patterns, and optionals (`if let`,
`guard let`, `??`, `!`) work as in Swift:

```swift
enum Shape {
    case circle(radius: Double)
    case rect(width: Double, height: Double)
    case dot

    var area: Double {
        switch self {
        case .circle(let r): return 3.0 * r * r
        case .rect(let w, let h): return w * h
        case .dot: return 0.0
        }
    }
}

enum Direction: Int {
    case north = 1, east, south, west
}

let shapes: [Shape] = [.circle(radius: 2.0), .rect(width: 3.0, height: 4.0), .dot]
for s in shapes {
    print(s.area)
}

let d = Direction(rawValue: 3)
if let d {
    print(d.rawValue)
}
print(Direction(rawValue: 9) == nil)

func describe(_ n: Int?) -> String {
    guard let n else { return "nothing" }
    return n > 9 ? "big" : "small"
}
print(describe(nil), describe(4), describe(40))
```

```output
12.0
12.0
0.0
3
true
nothing small big
```

### Errors

`throws`, `try`, `do`/`catch`, typed throws and `try?` look like Swift. Underneath, a throwing
function returns a Rust `Result`, so errors are ordinary values and there is no unwinding.

```swift
enum BankError: Error {
    case insufficientFunds(needed: Int)
}

func withdraw(_ amount: Int, from balance: inout Int) throws(BankError) {
    if amount > balance {
        throw .insufficientFunds(needed: amount - balance)
    }
    balance -= amount
}

var balance = 100
do {
    try withdraw(30, from: &balance)
    try withdraw(500, from: &balance)
} catch .insufficientFunds(let needed) {
    print("need \(needed) more")
}
print(balance)
```

```output
need 430 more
70
```

### Closures

Closures, trailing closures, `$0` shorthand and the usual collection methods are available:

```swift
let numbers = [1, 2, 3, 4, 5, 6]
let evens = numbers.filter { $0 % 2 == 0 }
let squares = evens.map { $0 * $0 }
let sum = squares.reduce(0, +)
print(evens, squares, sum)

func makeCounter() -> () -> Int {
    var count = 0
    return {
        count += 1
        return count
    }
}
var next = makeCounter()
print(next(), next(), next())
```

```output
[2, 4, 6] [4, 16, 36] 56
1 2 3
```

A closure that changes the variables it captured borrows them mutably while it is alive. A
returned closure owns what it captured; there are no shared capture boxes. See
[Closures](reference/closures.md).

### Protocols and generics

Protocols become Rust traits, and generics are monomorphized as in Rust:

```swift
protocol Shape {
    var name: String { get }
    func area() -> Double
}

extension Shape {
    func summary() -> String { "\(name): \(area())" }
}

struct Square: Shape {
    var side: Double
    var name: String { "square" }
    func area() -> Double { side * side }
}

func largest<T: Comparable>(_ a: T, _ b: T) -> T {
    a > b ? a : b
}

print(Square(side: 3.0).summary())
print(largest(3, 9), largest("apple", "pear"))
```

```output
square: 9.0
9 pear
```

### What is not there (yet)

RustySwift is a research prototype. Some Swift features are missing, and some never will be the same.
The ones you are most likely to hit:

- **Class inheritance** works as in Swift for the common cases: superclasses, `override`,
  `super`, casts, generic hierarchies and libraries' `open` classes. A few shapes, such as a
  hierarchy's conformance to `Comparable`, are still errors.
  See [Classes](reference/classes.md#inheritance).

[Differences from Swift](differences-from-swift.md) has the complete list, with the reasons.

---

## Part 2: RustySwift for Rust developers

RustySwift is Rust with Swift syntax. `rustyswiftc` is a rustc driver: it parses `.swift` source and
builds rustc's AST directly, with spans into your file. Type checking, the borrow checker, MIR and
codegen are rustc's. If you know what Rust does with a program, you know what RustySwift does with the
same program written in Swift syntax.

### The mapping

| Rust | RustySwift |
|---|---|
| `i64`, `f64`, `bool`, `String` | `Int`, `Double`, `Bool`, `String` |
| `i8` … `u64`, `f32` | `Int8` … `UInt64`, `Float` |
| `usize` | `UInt` (lengths, indices and counts of Rust std) |
| `Vec<T>`, `HashMap<K, V>`, `HashSet<T>` | `[T]`, `[K: V]`, `Set<T>` |
| `Option<T>`, `None`, `Some(x)` | `T?`, `nil`, `x` (wrapped automatically) or `.some(x)` |
| `Result<T, E>` | `throws(E) -> T`, or `Result<T, E>` |
| `(A, B)`, `()`, `!` | `(A, B)`, `Void`, `Never` |
| `struct` + `impl` | `struct` with methods inside, or `extension` |
| `trait`, `impl Trait for T` | `protocol`, `extension T: P` (or `struct T: P`) |
| `&T`, `&mut T` parameters | `borrowing T`, `inout T` |
| `&x`, `&mut x` arguments | `borrow x` (often implicit), `&x` |
| `x.clone()` | `copy x` |
| `&self`, `&mut self`, `self` | a method, a `mutating` method, a `consuming` method |
| `#[derive(Clone, Copy)]` | `: Copyable` |
| `#[derive(PartialEq)]`, `Eq + Hash` | `: Equatable`, `: Hashable` |
| `impl Display` | `: CustomStringConvertible` with `var description: String` |
| `match` | `switch` |
| `impl Trait`, `Box<dyn Trait>` | `some P`, `any P` |
| `|x| x + 1` | `{ x in x + 1 }` or `{ $0 + 1 }` |
| `println!("{} {}", a, b)` | `print(a, b)` |
| `format!("x = {x}")` | `"x = \(x)"` |
| a `thread_local!` `RefCell` checked on each access | a top-level `var` used by functions |
| `panic!` | `fatalError("…")` |

### Ownership is Rust's

Assignment and argument passing move. A `Copyable` type is copied; any other value is cloned
where it is used again, and the `implicit-copy` lint lists those clones. With
`--no-implicit-copies`, a use after a move is rustc's borrow-checker error, reported in Swift
terms:

```swift,fail,explicit
func consumeAll(_ v: consuming [Int]) -> Int { v.count }

let v = [1, 2, 3]
let n = consumeAll(v)
print(n, v.count)
```

```error
error[E0382]: borrow of moved value: `v`
let n = consumeAll(copy v)
```

`borrowing` is `&T`, `inout` is `&mut T`, and a method is `&self` unless it is `mutating`
(`&mut self`) or `consuming` (`self`):

```swift
struct Stack {
    var items: [Int] = []

    mutating func push(_ x: Int) { items.append(x) }   // &mut self
    var top: Int? { items.last }                        // &self
    consuming func finish() -> [Int] { items }          // self
}

var s = Stack()
s.push(1)
s.push(2)
print(s.top!)
let items = s.finish()
print(items)
```

```output
2
[1, 2]
```

### Integers are `i64`, and overflow traps

An integer literal is an `Int` (`i64`) unless its context says otherwise; it never falls back to
`i32`. Arithmetic overflow traps in every build mode (debug and `--release`), as in Swift, and
numeric conversions check their range instead of truncating like `as`:

```swift
let big = 1 << 40
let small: UInt8 = 200
print(big, small + 50)
print(Int8(exactly: 300) == nil, Int8(clamping: 300), Int8(truncatingIfNeeded: 300))
```

```output
1099511627776 250
true 127 44
```

```swift,trap
let n = 300
let byte = UInt8(n)
print(byte)
```

```trap
Not enough bits to represent the passed value
```

### Errors are `Result`

`throws(E)` is `Result<T, E>`, `throw e` is `return Err(e.into())`, and `try f()` is `f()?`.
Untyped `throws` uses `Box<dyn Error>`. `try?` is `.ok()`, and `try!` is `.unwrap()`.

```swift
struct ParseError: Error {}

func parse(_ s: String) throws(ParseError) -> Int {
    guard let n = Int(s) else { throw ParseError() }
    return n
}

func sum(_ a: String, _ b: String) throws(ParseError) -> Int {
    try parse(a) + parse(b)
}

print(try? sum("1", "2"), try? sum("1", "x"))
```

```output
Optional(3) nil
```

### Closures

A closure parameter `(A) -> B` is `impl FnMut(A) -> B`. A closure stored in a variable, a field or a
collection is an `Rc<dyn Fn(A) -> B>`, so copying it is cheap and shares it. A returned closure is
`impl FnMut` and captures by `move`.

```swift
struct Op {
    let name: String
    let apply: (Int) -> Int
}

let ops = [Op(name: "double", apply: { $0 * 2 }), Op(name: "inc", apply: { $0 + 1 })]
for op in borrow ops {
    print(op.name, op.apply(10))
}
```

```output
double 20
inc 11
```

### Using Rust's standard library

Any method of the underlying Rust type can be called by its Rust name, and a `typealias` can name
any type in `std`:

```swift
typealias SortedMap = std.collections.BTreeMap<String, Int>

var stock = SortedMap()
stock.insert("pear", 3)
stock.insert("apple", 5)
for (fruit, n) in stock.iter() {
    print(fruit, n)
}

let s = "Hello"
print(s.len(), s.to_lowercase())
```

```output
apple 5
pear 3
5 hello
```

See [Rust interop](reference/rust-interop.md) for what works today and what does not.

### What RustySwift adds on top of Rust

The runtime (`rustyswift-rt`) gives Rust's types Swift's API and some of Swift's semantics:

- `String.count` counts grapheme clusters (what a reader sees as characters), not bytes;
- `xs[i]` takes an `Int` index and traps when it is out of range, with Swift's message;
- `print` formats values the way Swift does (`Optional(3)`, `["a": 1]`, `1.0`);
- `copy x` works on every type without a function-typed field (it derives `Clone`).

```swift
let flag = "🇨🇭"
print(flag.count, flag.utf8.count)
let d: Double = 1
print(d, [1.5, 2])
```

```output
1 8
1.0 [1.5, 2.0]
```

### Diagnostics

rustc's errors are rewritten into Swift terms (`Vec<i64>` becomes `[Int]`, `.clone()` becomes
`copy`, `let mut` becomes `var`). When you are debugging the compiler itself, set
`RUSTYSWIFT_RUST_DIAGNOSTICS=1` to see rustc's untranslated output. The
[diagnostics guide](reference/diagnostics.md) explains the common errors.

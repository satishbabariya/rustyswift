# Values and ownership

This chapter is the heart of RustySwift. It is where RustySwift is Rust and not Swift, and where it
works hard to look like Swift anyway.

**Every value has exactly one owner.** Assigning a value, passing it to a function, or returning it
hands it to a new owner. There is no garbage collector, no reference counting on values and no
copy-on-write. The rules are Rust's, and rustc's borrow checker checks the generated code.

**Swift code still works.** Where a value is used again after it was handed on, the compiler
copies it there, as Swift does (logically) whenever it passes a value on. A value moves only at its
last use, a function that only reads a parameter borrows it, and a `for` loop over a collection
that is used again borrows the collection. The difference from Swift is the cost of a copy: it is
a real copy (`clone()`), proportional to the size of the value, not a reference-count increment.
The [`implicit-copy` lint](#seeing-the-copies) shows every one.

## Moves and implicit copies

```swift
let a = ["x", "y"]
let b = a          // a copy: `a` is used below
print(a.count, b)
```

```output
2 ["x", "y"]
```

A move is cheap: an array is three words (a pointer, a length and a capacity), and moving it copies
those three words and nothing else. A copy copies the elements too. The compiler copies only where
the value is used again; at its last use, a value moves:

```swift
func total(_ xs: [Int]) -> Int {
    var t = 0
    for x in xs { t += x }
    return t
}

var parts = [1, 2, 3]
parts.append(4)
let all = parts        // the last use of `parts`: a move, no copy
print(total(all))
```

```output
10
```

A value is handed on in all of these places:
- `let b = a` and `b = a`;
- passing `a` to an owned parameter (see below);
- returning `a` from a function;
- putting `a` into an array, a struct, an enum payload or a tuple;
- capturing `a` in an escaping closure;
- reading a non-`Copyable` stored property into a new variable (`let n = p.name`).

```swift
struct Person {
    var name: String
    var age: Int
}

let p = Person(name: "Ada", age: 36)
let n = p.name     // a copy of the name: `p.name` is used below
print(n, p.age)
print(p.name)
```

```output
Ada 36
Ada
```

A property of `self` in a method, a `borrowing` parameter's parts, and a variable a closure
captured are not the function's to give away: moving one copies it wherever it is.

Some moves cannot become copies, and they stay errors, as in Swift:
- `consume x` ends `x`'s lifetime, so a later use of `x` is an error;
- inside its function, a `borrowing` parameter cannot be moved out of, and a `consuming` one is
  not copied implicitly (SE-0377);
- a type whose stored properties cannot be copied (a closure stored in a struct, for example) is
  moved, and a use after the move is an error.

```swift,fail
let a = ["x", "y"]
let b = consume a
print(a.count)
```

```error
borrow of moved value: `a`
```

### Explicit copies only: `--no-implicit-copies`

`rustyswiftc --no-implicit-copies` (or `RUSTYSWIFT_IMPLICIT_COPIES=0`) turns implicit copies off.
Every move is then a move, a use after a move is an error, and the compiler suggests the `copy` or
`borrowing` that fixes it. This is RustySwift's original, fully explicit model:

```swift,fail,explicit
let a = ["x", "y"]
let b = a
print(a.count)
```

```error
error[E0382]: borrow of moved value: `a`
move occurs because `a` has type `[String]`, which is not `Copyable`
value moved here
```

### Seeing the copies

The `implicit-copy` lint reports every copy the compiler inserts, with the reason and the
spelled-out fix. It is allowed by default; `-W implicit-copy` makes each copy a warning, and
`-D implicit-copy` an error (with `rustyswift build`, pass it after `--`, or set
`RUSTYSWIFT_IMPLICIT_COPY_LINT=warn`):

```swift,fail,lint
func keep(_ v: [Int]) -> [[Int]] { [v] }
let xs = [1, 2]
let kept = keep(xs)
print(kept, xs)
```

```error
implicit copy of `xs`
`xs` is used again later, so it is copied here
help: write the copy explicitly: `copy xs`
```

`rustyswiftc --emit-implicit-copies` prints the same list without compiling.

The `unneeded-copy` lint is the other direction: it reports an explicit `copy x` that copies
nothing the program needs, which code written for `--no-implicit-copies` often has. A copy lent
to a `borrowing` parameter (declared, or inferred because the function only reads it) is one: the
compiler lends `x` itself instead. A copy at `x`'s last use is another: `x` could move. It is
allowed by default; `-W unneeded-copy` or `-D unneeded-copy` turn it on
(`RUSTYSWIFT_UNNEEDED_COPY_LINT=warn` for `rustyswift build`):

```swift,fail,unneeded
func total(_ v: [Int]) -> Int { v.reduce(0, +) }
let xs = [1, 2]
print(total(copy xs))
let ys = copy xs
print(ys)
```

```error
unneeded copy of `xs`
`xs` is lent to a `borrowing` parameter, which cannot change or keep it
`xs` is not used after this, so it can move instead
help: remove `copy`
```

## `Copyable` types

A `Copyable` type is copied instead of moved, bit for bit, like an `Int`. These types are
`Copyable` (Rust's `Copy`):

- `Int`, all sized integers, `Double`, `Float`, `Bool`, `Character`;
- tuples of `Copyable` types;
- enums without associated values;
- your own structs and enums that declare `: Copyable`.

```swift
struct Point: Copyable {
    var x: Int
    var y: Int
}

let p = Point(x: 1, y: 2)
var q = p          // a copy
q.x = 10
print(p.x, q.x)

enum Light { case red, green }
let l = Light.red
let m = l          // enums without payloads are Copyable automatically
print(l == m)
```

```output
1 10
true
```

A type can only be `Copyable` when all its stored properties are:

```swift,fail
struct Named: Copyable {
    var name: String
}
```

```error
the trait `Copyable` cannot be implemented for this type
this field does not implement `Copyable`
```

A struct or enum that holds a value which cannot be copied at all, such as a thread's join handle
or a channel's receiver, declares `: ~Copyable`, as in Swift. It then gets no `copy` (no Rust
`Clone`); it moves, and `mutating` and `consuming` methods work as usual:

```swift
struct Workers: ~Copyable {
    var handles: [std.thread.JoinHandle<Int>] = []

    mutating func start(_ n: Int) {
        handles.append(std.thread.spawn { n * 10 })
    }

    mutating func total() -> Int {
        var sum = 0
        while let h = handles.popLast() {
            sum += h.join().unwrap()
        }
        return sum
    }
}

var w = Workers()
w.start(1)
w.start(2)
print(w.total())
```

```output
30
```

A generic parameter is implicitly `Copyable` too (a Rust `Clone` bound). `T: ~Copyable` drops that
bound, so the function also takes `~Copyable` types, and its body may move a `T` but not copy one.
The standard library's `swap<T: ~Copyable & ~Escapable>` is declared this way. `~Escapable` also
drops the implicit `'static`, so the function takes values that borrow, such as Rust references:

```swift
struct Ticket: ~Copyable {
    let seat: Int
}
func exchange<T: ~Copyable>(_ a: inout T, _ b: inout T) {
    swap(&a, &b)
}
var front = Ticket(seat: 1)
var back = Ticket(seat: 9)
exchange(&front, &back)
print(front.seat, back.seat)
```

```output
9 1
```

## `copy`: explicit copies

`copy x` makes an independent copy of `x` (Rust's `x.clone()`). It works for every type without a
function-typed field: strings, arrays, dictionaries, and your own structs and enums, which get
`Clone` automatically. An explicit copy is never needed for correctness, but it documents a copy
the reader should see, and the `implicit-copy` lint does not report it.

```swift
let a = ["x", "y"]
var b = copy a
b.append("z")
print(a, b)
```

```output
["x", "y"] ["x", "y", "z"]
```

## `consume`

`consume x` moves `x` explicitly. It changes nothing (a non-`Copyable` value moves anyway), but it
documents the intent, and on a `Copyable` value it ends the variable's lifetime instead of copying.
`_ = consume x` ends the lifetime at once: the value is destroyed there (a class object's `deinit`
runs), not at the end of the scope.

```swift
let a = "text"
let b = consume a
print(b)
```

```output
text
```

## Parameters: owned, `borrowing`, `inout`

A parameter declares how the function uses its argument:

| parameter | Rust | the function… | the caller writes | after the call, the caller… |
|---|---|---|---|---|
| `x: T` | `x: T`, or `&T` if inferred | owns `x`, or borrows it if it only reads it | `f(x)` | still has `x` (a copy was passed, if `x` was owned and used again) |
| `x: consuming T` | `x: T` | owns `x`, never inferred | `f(x)` | still has `x` (a copy was passed, if `x` was used again) |
| `x: borrowing T` | `x: &T` | reads `x` | `f(x)` or `f(borrow x)` | still has `x` |
| `x: inout T` | `x: &mut T` | reads and changes `x` | `f(&x)` | has the changed `x` |

```swift
func count(_ xs: borrowing [String]) -> Int {
    xs.count
}

func addGreeting(_ xs: inout [String]) {
    xs.append("hello")
}

func finish(_ xs: consuming [String]) -> String {
    xs.joined(separator: ", ")
}

var words = ["hi"]
print(count(words))
addGreeting(&words)
print(count(borrow words))
let text = finish(words)
print(text)
```

```output
1
2
hi, hello
```

**The default is owned, and inferred.** A parameter with no convention is owned, as declared, but
a function that only reads it takes it by borrow, as if it said `borrowing`: the compiler infers
that from the body. A caller then lends its value and keeps it, as in Swift. When the function
keeps the value (stores it, returns it, captures it in an escaping closure, or passes it to an
owned parameter), the parameter stays owned, and a caller that still uses its value afterwards
gives it a copy.

```swift
func show(_ s: String) { print(s) }   // only reads `s`: inferred `borrowing`

var kept: [String] = []
func keep(_ s: String) { kept.append(s) }   // stores `s`: owned

let s = "hi"
show(s)
show(s)
keep(s)          // a copy: `s` is used again below
print(s, kept)
```

```output
hi
hi
hi ["hi"]
```

Functions that a library makes `public`, protocol requirements and the methods that implement
them, initializers, class members, `async` functions, and functions used as values (`xs.map(f)`)
keep the convention they declare: their signature is part of a contract the body cannot change.

A `borrowing` parameter cannot be changed, and it cannot be moved out of:

```swift,fail
func steal(_ xs: borrowing [Int]) -> [Int] {
    xs
}
```

```error
cannot move out of
which is behind a shared reference
copy xs
```

To return something built from a borrowed value, copy it: `copy xs`, as the compiler suggests.

## Method receivers

Methods follow the same three conventions for `self`:

| method | Rust receiver | can change `self` | can be called on |
|---|---|---|---|
| `func f()` | `&self` | no | a `let` or a `var` |
| `mutating func f()` | `&mut self` | yes | a `var` only |
| `consuming func f()` | `self` | it owns `self` | any value; the value is moved |

```swift,fail
struct Builder {
    var parts: [String] = []
    mutating func add(_ p: String) { parts.append(p) }
    consuming func build() -> String { parts.joined(separator: "-") }
}

var b = Builder()
b.add("a")
b.add("b")
let s = b.build()   // `b` is consumed here
print(s)
b.add("c")          // error: `b` was moved
```

```error
`b` moved due to this method call
```

## Borrows and exclusivity

A borrow lasts as long as it is used. While a value is borrowed, it cannot be changed or moved;
while it is borrowed mutably (`inout`), it cannot be used at all. `borrow x` creates a borrow you
can keep in a local:

```swift,fail
var xs = [1, 2]
let first = borrow xs
xs.append(3)        // error: `xs` is borrowed by `first`
print(first)
```

```error
cannot borrow `xs` as mutable because it is also borrowed as immutable
```

This is the same exclusivity rule Swift enforces (dynamically, for class properties, and
statically, for `inout` arguments), applied to everything except class properties at compile
time. The `var` properties of a class are checked at run time, as in Swift; see
[Classes](classes.md#exclusivity). Two `inout`
arguments may not refer to the same variable:

```swift,fail
func addInto(_ a: inout Int, _ b: inout Int) { a += b }

var x = 1
addInto(&x, &x)
```

```error
cannot borrow `x` as mutable more than once at a time
```

## Loops

`for x in xs` borrows `xs` when `xs` is used again after the loop (or is a property of `self`, or a
borrowed parameter), and the loop body does not change it. Each `x` is then a borrow of an element,
copied where it is moved. Otherwise, the loop consumes `xs`: at its last use, or when the body
changes it, in which case the loop iterates a copy, as in Swift.

```swift
let names = ["ann", "bob"]
for n in names {             // borrows `names`, which is used below
    print(n)
}
print(names.count)

for n in names {             // the last use: consumes `names`
    print(n.count)
}
```

```output
ann
bob
2
3
3
```

`for x in borrow xs` (or `xs.iter()`) says it explicitly. A `Copyable` element (an `Int`, for
example) is copied out of the borrow, so you can use it as a plain value. Over a generic sequence
parameter (`S: Sequence where S.Element == T`), `for x in borrow s` reads the elements in place
too, even when the caller passed `borrow xs`; see
[standard protocols](generics-and-protocols.md#standard-protocols).

## Pattern bindings

A `switch` over a variable that is used again afterwards matches it in place, as does a `switch`
over `self` in a method or over a borrowed parameter: the bindings are borrows, and each one is
copied only where it is moved. (A `switch` whose arms change the variable, or bind with `var`,
matches a copy of it instead.) A `switch` over a value at its last use moves it, and its bindings
own their parts. `switch borrow x` matches in place explicitly.

```swift
enum Token {
    case word(String)
    case end
}

extension Token {
    func text() -> String {
        switch self {
        case .word(let w): return w   // `w` borrows the payload; returning it copies it
        case .end: return "<end>"
        }
    }
}

let t = Token.word("hi")
switch t {
case .word(let w): print("word", w)
case .end: print("end")
}
print(t.text())
```

```output
word hi
hi
```

## Closures and captures

A closure that does not escape borrows what it uses. A closure that is stored or returned owns
its captures (it is a `move` closure). There is no shared capture box: after a closure has
captured a variable by move, the variable is gone from the enclosing scope. See
[Closures](closures.md).

## How this differs from Swift

| Swift | RustySwift |
|---|---|
| `let b = a` copies `a` (copy-on-write for arrays, strings, dictionaries) | copies `a` (a full copy) if `a` is used again, and moves it otherwise |
| parameters are borrowed; the compiler copies when needed | parameters a function only reads are borrowed (inferred); the others are owned, and callers copy when needed |
| `for x in xs` iterates a copy | borrows `xs`, or consumes it at its last use |
| exclusivity is checked at run time for class properties and globals | checked at compile time, except class `var` properties and globals (at run time, as in Swift) |
| `consume`, `borrowing`, `consuming` are for `~Copyable` types | they apply to every type, with the same meaning: no implicit copies |
| a copy is O(1) (a reference count) until a write | a copy is O(n), made where the value is used again |

With `--no-implicit-copies`, every type that does not declare `Copyable` behaves like a Swift
`~Copyable` type (Swift 5.9's noncopyable types), except that it can still be copied explicitly
with `copy`.

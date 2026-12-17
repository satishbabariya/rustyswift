# Values and ownership

This chapter is the heart of rustyswift. It is where RustySwift is Rust and not Swift.

**Every value has exactly one owner.** Assigning a value, passing it to a function, or returning it
**moves** it to a new owner, unless its type is `Copyable`. Using a value after it has moved is a
compile-time error. There is no garbage collector, no reference counting and no copy-on-write. The
rules are Rust's, and they are checked by rustc's borrow checker.

## Moves

```swift,fail
let a = ["x", "y"]
let b = a          // `a` moves into `b`
print(a.count)     // error: `a` was moved
```

```error
error[E0382]: borrow of moved value: `a`
move occurs because `a` has type `[String]`, which is not `Copyable`
value moved here
```

A move is cheap: an array is three words (a pointer, a length and a capacity), and moving it copies
those three words and nothing else. The old variable simply stops being usable.

Values move in all of these places:

- `let b = a` and `b = a`;
- passing `a` to an owned parameter (the default; see below);
- returning `a` from a function;
- putting `a` into an array, a struct, an enum payload or a tuple;
- `for x in a` (the loop takes the collection apart);
- capturing `a` in an escaping closure;
- reading a non-`Copyable` stored property into a new variable (`let n = p.name` moves `name` out
  of `p`, and `p.name` cannot be used afterwards).

```swift,fail
struct Person {
    var name: String
    var age: Int
}

let p = Person(name: "Ada", age: 36)
let n = p.name     // moves the name out of `p`
print(n, p.age)    // fine: `age` is still there
print(p.name)      // error
```

```error
error[E0382]: borrow of moved value: `p.name`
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

## `copy`: explicit copies

`copy x` makes an independent copy of `x` (Rust's `x.clone()`). It works for every type without a
function-typed field: strings, arrays, dictionaries, and your own structs and enums, which get
`Clone` automatically. The cost is visible in the source: copying an array copies all its elements.

```swift
let a = ["x", "y"]
var b = copy a
b.append("z")
print(a, b)
```

```output
["x", "y"] ["x", "y", "z"]
```

When you use a moved value, the compiler suggests the `copy` that would fix it:

```swift,fail
func show(_ s: String) { print(s) }

let s = "hi"
show(s)
show(s)
```

```error
error[E0382]: use of moved value: `s`
if function `show` only reads it, consider declaring this parameter `borrowing`
show(copy s)
```

The better fix is usually the other one it mentions: make the parameter `borrowing`.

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
| `x: T` | `x: T` | owns `x` | `f(x)` | cannot use `x` (unless `T` is `Copyable`) |
| `x: consuming T` | `x: T` | owns `x` (same as above, spelled out) | `f(x)` | cannot use `x` |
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

**The default is owned.** This is the opposite of Swift, where a parameter is borrowed by default
and the compiler copies when it must. In RustySwift, a function that only reads a non-`Copyable`
argument should say `borrowing`, or every caller has to give up its value (or `copy` it).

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

`for x in xs` consumes `xs` (Rust's `IntoIterator`). Loop over a borrow to keep the collection:

```swift
let names = ["ann", "bob"]
for n in borrow names {       // or: for n in names.iter()
    print(n)
}
print(names.count)

for n in names {              // consumes `names`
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

Inside `for x in borrow xs`, each `x` is a borrow of an element. A `Copyable` element (an `Int`, for
example) is copied out, so you can use it as a plain value.

## Pattern bindings borrow or move

A `switch` over a value moves the bound payloads out of it. Switch over `borrow x` to keep `x`;
the bindings are then borrows, and `copy` turns one into an owned value. Inside a method,
`switch self` always borrows, and so does a `switch` over a `borrowing` parameter.

```swift
enum Token {
    case word(String)
    case end
}

extension Token {
    func text() -> String {
        switch self {
        case .word(let w): return copy w   // `w` is a borrow of the payload
        case .end: return "<end>"
        }
    }
}

let t = Token.word("hi")
switch borrow t {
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
| `let b = a` copies `a` (copy-on-write for arrays, strings, dictionaries) | moves `a`; `copy a` copies |
| parameters are borrowed; the compiler copies when needed | parameters are owned; write `borrowing` to borrow |
| `for x in xs` iterates a copy | consumes `xs`; write `for x in borrow xs` |
| exclusivity is checked at run time for class properties and globals | checked at compile time, except class `var` properties and globals (at run time, as in Swift) |
| `consume`, `borrowing`, `consuming` are for `~Copyable` types | they apply to every type |
| implicit copies of structs, strings, arrays | only `Copyable` types are copied implicitly |

Swift 5.9's noncopyable types (`~Copyable`) are the closest Swift equivalent: in RustySwift, every type
that does not declare `Copyable` behaves like a Swift `~Copyable` type, except that it can still be
copied explicitly with `copy`.

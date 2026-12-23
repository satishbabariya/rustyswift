# Differences from Swift

RustySwift reads like Swift but is not Swift. It does not try to compile existing Swift programs. This
chapter lists every difference we know of, in two parts:

1. **Differences by design.** RustySwift's semantics are Rust's. These will not change, and each comes
   with its reason.
2. **Not implemented yet.** Swift features that RustySwift intends to support, or has not decided
   about. Each links to its issue where there is one.

The examples here are compiled by the doc tests, like every other chapter.

## Part 1: differences by design

### A copy is a real copy

`let b = a` copies `a` when `a` is used again, and moves it otherwise, so Swift code that uses a
value after passing it on compiles and behaves as in Swift. The difference is the cost: Swift's
copy is a reference-count increment, with the elements copied on the first write
(copy-on-write); RustySwift's copy is a `clone()` of the whole value, made where the compiler
inserts it. A getter, subscript or method that returns one of its own stored properties
(`var title: String { name }`) returns a copy, as in Swift, since the property stays in the value.

**Why:** RustySwift has no reference counting and no garbage collector, and every value has one owner.
That is what lets rustc's borrow checker verify the program and compile it to the same code as
Rust. Copy-on-write needs a reference count on every array, string and dictionary. To keep copies
rare, the compiler moves a value at its last use, borrows a parameter the function only reads,
and borrows the collection of a `for` loop that is used again. The `implicit-copy` lint
(`-W implicit-copy`) shows every copy, and `--no-implicit-copies` turns them off: every move is
then explicit, and a use after a move is an error. See
[Values and ownership](reference/ownership.md).

```swift
let a = [1, 2]
let b = a          // a copy: `a` is used below
let c = a          // the last use of `a`: a move
print(b, c)
```

```output
[1, 2] [1, 2]
```

### Parameter conventions are inferred

A parameter `x: T` with no convention is owned if the function keeps it (stores it, returns it,
captures it in an escaping closure, passes it to an owned parameter), and borrowed (`&T`)
otherwise. Swift borrows by default and copies when the callee keeps the value; RustySwift decides
per function, so a caller copies only for a function that keeps its argument. `public` functions,
protocol requirements and their implementations, initializers, class members, `async` functions
and functions used as values keep the declared convention (owned, unless written `borrowing`).

**Why:** this is Rust's model (`fn f(x: T)` or `fn f(x: &T)`) chosen for you. A function's
inferred convention depends on its body, so it is not inferred where a signature is a contract:
across a library's interface, a protocol, or a function value's type.

### `for x in xs` borrows or consumes `xs`

The loop borrows `xs` when `xs` is used again and the body does not change it, and consumes it
otherwise (at its last use). A loop whose body changes the collection iterates a copy, as in
Swift.

**Why:** it is Rust's `IntoIterator`, over `&xs` or `xs`. A variable of class references that the
loop consumes is iterated by a copy (an `Rc` bump per element), so no object is released, and no
`deinit` runs, in the middle of the loop.

### `borrowing`, `consuming`, `consume` and `copy` apply to every type

In Swift they matter mostly for `~Copyable` types. In RustySwift they work on every type, with
Swift's meaning: a `borrowing` or `consuming` parameter, and a value after `consume`, are never
copied implicitly. With `--no-implicit-copies`, every non-`Copyable` type behaves like a Swift
`~Copyable` type, except that it can always be copied explicitly with `copy`.

### Exclusivity is checked at compile time, everywhere

Overlapping access to a variable (changing it while it is borrowed, two `inout` borrows of one
variable) is a compile-time error. Swift checks some of these statically and the rest at run time.

**Why:** it is the borrow checker. Arguments are evaluated before a mutable borrow starts, so
`a[i] = a[j]` and `a.swapAt(0, a.count - 1)` work; a borrow that is kept in a variable
(`let view = borrow a`) and used after `a` changes does not.
Class `var` properties and global variables are the exception: they are checked at run time, as
in Swift.

### Only escaping closures share captured variables

A Swift closure captures every variable by reference, through a shared box. A RustySwift closure
that does not escape borrows its captures, and one that changes them borrows them mutably while it is
alive. An escaping closure (stored, returned, or passed to an `@escaping` parameter) shares a
variable through a box, `Rc<rustyswift_rt::Field<T>>`, when it or the enclosing code changes the
variable after the closure is made, so changes are visible on both sides as in Swift; it copies the
variables nobody changes.

**Why:** a box is reference-counted, mutable shared state, which costs an allocation and a check
on each access. Rust closures give the same behaviour without it wherever no one can see the
difference. See [Closures](reference/closures.md#escaping-closures-share-the-variables-they-change).

### A stored closure is reference-counted

A closure stored in a variable, field or collection is an `Rc<dyn Fn>`; copying it shares it.
**Why:** Swift closures are reference types, and this keeps arrays of closures copyable.

### Errors are `Result` values

A throwing function returns `Result<T, E>`; `try` is `?`. Untyped `throws` is
`Result<T, Box<dyn Error>>`. **Why:** it is Rust's error model, so RustySwift functions and Rust
functions can call each other with no translation. The behaviour is the same as Swift's (Swift's
errors are not exceptions either), but the representation is visible in error messages: a call
without `try` is reported as a type mismatch involving a `Result`. An error stored as a value of
type `any Error` (a variable, property, element or `Result` payload) is a shared reference to the
thrown error, so it can be copied as in Swift; it is thrown again as it was. An error held as `any Error`
prints its own description: `failure(timeout)`, where Swift prints `failure(main.NetError.timeout)`.
A generic error type (`enum GraphError<Node>: Error`) is an `Error` only for type arguments that
can be printed. Swift requires them to be `Sendable` instead. A `catch GraphError.missing(let n)`
on an untyped `throws` needs the type arguments to be known from the clause. With typed throws they
always are.

A `rethrows` algorithm of the standard library (`sorted(by:)`, `reduce`, `split(whereSeparator:)`, …)
is compiled twice, once for a closure that throws and once for one that does not; the call picks
one by its closure. **Why:** a closure that throws returns a `Result`, so it has a different type
from one that does not, and the plain algorithm stays as fast as before. A String's
`split(maxSplits:…)` and `split(omittingEmptySubsequences:…)`, and a Substring's
`split`, `prefix(while:)` and `drop(while:)`, take only a closure that does not throw.

### `Int` is always 64 bits; `UInt` is word-sized

`Int` is `i64` on every target. Swift's `Int` is pointer-sized, which is 64 bits on every platform
Swift ships on. **Why:** a fixed size is simpler to reason about and matches what Swift programs
assume in practice.

`UInt` is Rust's `usize`. It is word-sized, as Swift's `UInt` is, and it is the type of Rust std's
lengths, indices, capacities and counts (`s.len()`, `xs.chunks(n)`, `sync_channel(n)`). `UInt64`
is `u64`. An integer literal passed directly to a Rust method (`xs.chunks(2)`) takes the
parameter's type, as in Rust; so does one passed to a std function whose parameter is a fixed
integer type, such as `sync_channel(4)`, `std.process.exit(0)` and `Duration.from_millis(5)`.
Any other integer literal passed to a Rust function is an `Int`, so `Mutex.new(0)` holds an
`Int`. Convert other values explicitly, with `UInt(n)` or `Int(s.len())`.

### Dynamic casts ask the value, or a table the compiler builds

Rust values carry no type metadata, so `is`, `as?` and `as!` work on the values that can be seen
as Rust's `&dyn Any`: an `Any`, an `any P` (or `any A & B`), a value of a generic type `T`, a
function, or a value of a concrete type, optionally wrapped in an `Optional`. They also work on
errors (an `any Error` is a `Box<dyn Error>`) and on class references, whose objects know their
class; see [Classes](reference/classes.md#casts).

- `Any` is a box (`Box<dyn SwiftAny>`) that holds a copy of any value. Putting an `any P` into an
  `Any` puts in the value the existential holds, as Swift does. A class object stays itself, so
  the `Any` casts to its class.
- A cast to a type (`x as? Int`, `x as! Point`, `x is [Int]`, `x as? T`,
  `x as? (Int) -> Int`) compares the exact type. A cast to a class also accepts a subclass.
- A cast to a protocol (`x as? any P`, `x is P`, `x as? any A & B`, a `typealias` of a
  composition) first asks the value. Every struct and enum, generic ones too, lists the
  protocols it conforms to for every type argument; an `any P` and an `Any` holding one answer
  through it. Then the cast tries a table the compiler emits for each protocol the program casts
  to: the non-generic types that conform, of this module or another (a class, or a standard type
  such as `Int` that an extension makes conform). Conformances inherited through a refined
  protocol or a superclass count.
- `x is Equatable`, `Hashable`, `Comparable` and `CustomStringConvertible` work the same way.
  The standard types answer for themselves (`[1, 2]` is `Equatable`, `[Any]` is not), and so does
  an enum without payloads, which is `Hashable` without saying so.

Differences:

- A few conformances are seen by neither the value nor the table. The compiler warns at the cast
  about each:
  - a conformance that depends on the type arguments (`extension Box: P where T: Equatable`);
  - a generic class's conformance;
  - the conformance of a generic type, for a value of a generic parameter type `T` or an `Any`
    made from one;
  - the conformance this module gives a generic type of another module;
  - a generic type, in a cast to a composition with `as?`.
- `x is P` works for any protocol of the program, one with associated types too. `x as? any P`
  needs `P` usable as `any P`. There is no `any CustomStringConvertible`, a cast to `any Equatable` or `any Hashable` is not
  supported, and some protocols with associated types have no `any P` (see below), so casting to
  one with `as?` is an error; test with `is`.
- `any P` of a protocol with associated types: a protocol with a `where` clause other than
  bounds on its associated types or `==` on an inherited one, or a class-constrained one that
  refines `Sendable`, has no `any P` yet (an error). A class-constrained protocol's requirement
  cannot have `Self` in a function type or a dictionary's key (an error). A generic
  requirement called on `any P` gets `Any` for its type parameters (a type parameter with a
  constraint other than `CustomStringConvertible` is an error there, and so is opening such an
  `any P`). `any Hashable` (and `any Equatable`, `any Comparable`) values compare with `==`,
  which Swift does not allow on them.
- A value of a type that does not print (such as a struct with a closure property) prints as
  `<value>` inside an `Any`.
- There is no `Mirror`. `type(of: x)` is the static type of `x` (printing it prints the type's
  name), except for a class object, whose `type(of:)` is its dynamic class. The metatypes of a class
  hierarchy with overridable type members (`class func`, `class var`, `required init`) are values
  that dispatch on the class (`let t: Shape.Type = Triangle.self; t.describe()`); see
  [Classes](reference/classes.md#type-members-and-metatypes).

```swift
protocol Named { var name: String { get } }
struct Robot: Named { var name: String }
struct Crate<T>: Named { var items: [T]; var name: String { "crate of \(items.count)" } }
extension Int: Named { var name: String { "number \(self)" } }
let things: [Any] = [Robot(name: "R2"), Crate(items: ["a", "b"]), 7, "text"]
for t in things {
    if let n = t as? any Named { print(n.name) } else { print("not named:", t, t is any Equatable) }
}
```

```output
R2
crate of 2
number 7
not named: text true
```

**Why:** Generics are compiled per type, and `any P` is a trait object with a vtable for `P` only.
A Rust value cannot be asked which traits its type implements, so each type lists its
conformances itself, and the compiler lists the rest in the tables. A generic impl cannot list a
conformance that holds only for some type arguments.

```swift,fail
let x: Any = 3
if let d = x as? CustomStringConvertible { print(d.description) }
```

```error
dynamic cast from 'Any' to 'CustomStringConvertible' is not supported in rustyswift
```

### Globals belong to the main thread and are checked when used

Top-level variables are globals, as in a Swift script (see
[Declarations](reference/declarations.md)). They differ from Swift's in four ways:

- Using a global of `main.swift` before its declaration has run traps ("used before its
  declaration ran"). Swift reads zeroed memory.
- Using a global from a thread other than the main thread traps. Swift 6 rejects it at compile
  time, because top-level variables are `@MainActor`.
- Every access is checked for exclusivity at run time, as for class properties, and costs a
  borrow flag; a hot loop over a global is slower than over a local.
- A top-level variable that no function uses is a local of `main`, so a class object it holds is
  destroyed when `main` returns. Swift never destroys globals; neither does RustySwift for the ones
  functions use.

**Why:** a global is a thread-local cell, so the runtime needs no `unsafe` and no `Sync` bound
(globals often hold class objects, which are not thread-safe).

### Overloading by type is limited

Two functions can share a base name when their labels differ, or when only their parameter types
differ; generic functions, functions with default or variadic parameters, and `public` functions
can be overloaded this way too. Each overload gets its own Rust name, built from a hash of its
signature (`describe_ts1a2b3c4d`), and a call is resolved by the argument types the compiler can
see: a concrete parameter type is preferred to a generic one, and an overload that leaves fewer
defaulted arguments out is preferred. The differences:

- A referenced but uncalled overloaded name (`let f = describe`) is an error.
- Overloads that differ only in their result type are chosen by the type an annotation, a
  parameter, an `as` coercion, a `return` or an operator's other operand (`value() + 1`)
  gives the call; Swift's solver also weighs other uses of the result, where RustySwift may
  report the call as ambiguous.
- Methods named like a protocol requirement must differ in labels: a witness is found by name.
- Local functions (declared in a function body) cannot be overloaded by parameter type; give
  them different labels. Initializers can be (`init(_ x: Int)` and `init(_ x: String)`), except
  with the labels of an `init` that a protocol the type conforms to requires, since the witness
  is found by its labels.
- There is no constraint solver. Arguments are typed from what is written locally: literals,
  annotated and inferred locals, the results of resolved calls and of closures held in locals,
  and a closure argument's written signature, `$n` count and one-expression body. An argument
  whose type is still unknown fits every overload, so such a call can be ambiguous where Swift
  picks one.
- A generic parameter's constraints are checked against the conformances RustySwift knows (the
  crate's declarations and the standard numeric, string and collection types).

**Why:** a function's Rust name is built from its labels (`move(by:)` is `move__by`) and Rust has
no overloading by type. The hashed name depends only on the declaration, so a library's client
gives the overloads in the library's interface the same Rust names.

### Generic parameters are implicitly `Clone`

Every generic type parameter can be `copy`'d. **Why:** it mirrors Swift's implicit `Copyable`
requirement and lets generic algorithms copy elements out of a collection. A generic type cannot
be used with a type that has a function-typed field (which cannot be cloned).

A generic function or method that prints a value of its type parameter (`print(x)`, `"\(x)"`)
gets an implied bound, so it cannot be called with a type that RustySwift cannot print (again, a
struct with a function-typed field). A method that only calls such a printer indirectly, through a
call RustySwift does not follow, does not get the bound and fails to compile; call the printer through
`self` or by name. **Why:** a Rust generic can only use what its bounds provide.

### A `private` name and an internal one in different files

When one file declares a `private` top-level `x` and another file declares an internal `x`, uses
in the first file mean its private `x`, and uses elsewhere mean the internal one. Swift may report
an ambiguous use in the first file. **Why:** the private declaration is renamed per file before
the files are combined.

### `private(set)` does not restrict the setter

`private(set) var total = 0` (and `fileprivate(set)`, `internal(set)`) is accepted, and the
property's setter has the property's own access level. `private` itself is Swift's: see
[Access control](reference/modules.md#access-control). **Why:** a Rust field has one visibility
for reading and writing, and the compiler does not check assignments against the setter's level
yet.

### A bare name in a pattern is an error

`case x:` is rejected; write `case let x:` to bind, or `.x` for an enum case. **Why:** in Rust a
bare name in a pattern binds a new variable and matches everything, so `case expected:` would
silently become a catch-all.

### Dictionary and Set keys of type `String` are compared byte for byte

**Why:** `HashMap` uses the key type's own `Eq` and `Hash`, and normalizing every key on every
operation would be slow and would miss keys built by Rust code. `Character` keys are canonical.
See [Strings](reference/strings.md).

### The trap message of an overflow is Rust's

Overflow traps as in Swift, with Rust's message (`attempt to add with overflow`). Index-out-of-range
and conversion traps use Swift's messages.

### Codable is serde

`Codable` is synthesized by serde's derives, when the package depends on serde, and JSON is
serde_json's (`try serde_json.to_string(p)`, `try serde_json.from_str(text)`). There is no
`JSONEncoder` or `JSONDecoder`. The JSON differs from Swift's in a few places:
- A whole `Double` is written `2.0`; Swift writes `2`.
- A case without a payload is `"point"`; Swift writes `{"point":{}}`.
- An unlabeled payload is `{"polygon":[…]}`; Swift writes `{"polygon":{"_0":[…]}}`.
- Decoding errors are serde's messages ("missing field `id` at line 1 column 17"), not
  `DecodingError` values.
- Strategies such as `.convertToSnakeCase` have no equivalent: rename with `CodingKeys` or
  `@serde(rename: …)`.

A custom `encode(to:)` or `init(from:)` is an error (rustyswift has no `Encoder` or `Decoder`), and
so is a `Codable` class. Without serde, `Codable` is accepted and does nothing. See
[Rust interop](reference/rust-interop.md#codable).

### Additions that Swift does not have

- Single-quoted character literals: `'x'`.
- `@derive(…)` for Rust derives, and Rust attributes such as `@serde(rename: "id")` or
  `@tokio.main`.
- Rust paths in expressions: `std.cmp.max(1, 2)`, `serde_json.to_string(borrow p)`.
- Rust methods and Rust types (`s.len()`, `std.collections.BTreeMap<K, V>`); see
  [Rust interop](reference/rust-interop.md).
- `borrow x` as an expression, giving a shared borrow that can be kept in a local.
- A property wrapper on a global variable (`@Clamped(0...10) var level = 5` at the top level). Swift
  6 rejects it ("property wrappers are not yet supported in top-level code"); in RustySwift the
  storage `_level` is a global like any other, and a trap names it (`global variable '_level'
  used before its declaration ran`). See [Property wrappers](reference/declarations.md#property-wrappers).
- `.pointee` on a Rust value that refers to another (`MutexGuard`, `RefMut`, `&mut V`) reads or
  assigns the value it refers to (`guard.pointee += 1`). Assigning to a call's result assigns
  through it (`counts.entry(k).or_insert(0) += 1`). In Swift, `pointee` exists only on unsafe
  pointers, and a call is never an assignment target.
- `#name(…)` calls a Rust macro (`#vec(1, 2)`, `#writeln(&out, "{}", x)`,
  `#serde_json.json(p)`), with Swift expressions as its arguments; a program cannot declare a macro
  of its own ([Rust macros](reference/rust-interop.md#rust-macros)). Swift's `#line`, `#file`,
  `#fileID`, `#filePath`, `#column`, `#function`, `#warning` and `#error` keep their meaning.

### Class references are counted, and inheritance has limits

A class reference is an `Rc`: `let b = a` moves the reference at `a`'s last use and adds a second
reference (an `Rc` clone, not a copy of the object) when `a` is used again; `copy a` writes that
explicitly. A class object is `Sendable` only when Swift 6 allows it (a `final class` whose
stored properties are all `let`s of Sendable types); such a class is an `Arc`
([Sendable](reference/concurrency.md#sendable)).

Single inheritance works for the common cases: a superclass, `override` of methods, properties
and subscripts, `super`, upcasts and dynamic dispatch, with Swift's initializer rules, casts
(`as?`, `as!`, `is`), inherited protocol conformances, `T: Base` constraints, `deinit` chains,
generic superclasses and subclasses (`IntBox: Box<Int>`, `Sub<T>: Box<T>`), subclasses of a
library's `open` classes, generic ones included, and overridden `class func` and `class var`
members dispatched through metatypes (`type(of: obj).make()`, `Self.make()`, `t.init()` with
`t: Base.Type`), failable, throwing and `async` ones included. Overriding a generic `class func`,
or a `class` member of a generic class, is an error for now.
These are errors for now: a hierarchy's conformances to the standard library protocols other
than `Equatable`, `Hashable`, `Comparable`, `Error`, `Identifiable`, `Sendable`, `Codable` and
the description protocols (those work, generic classes included), or to protocols with
associated types; a static requirement whose type mentions `Self` (`static func make() ->
Self`) or that a generic class of a hierarchy meets (other static requirements work); a `where`
clause on a generic class in a hierarchy that constrains more than its type parameters (`where S.Element: Equatable`; `where T: P` works). Two more are errors,
each message saying what to
write instead: a generic constraint to a class without subclasses (`T: Puppy`, which admits only
`Puppy`: write `Puppy`), and a client's subclass adopting a protocol through a method that a
library's class declares (declare the conformance in the library). The second is because the
library's dispatch trait and the protocol would both have the method, which Rust calls
ambiguous; within one module the compiler renames the class's method to avoid it.
Another module's subclass can override a library's `open` generic method only when each type
parameter is constrained by one protocol and is only the type of parameters passed by value; the
method's bodies then see each type parameter as the erased `any P`, so `T.self` names that type.
A method returning `Self` has the type of the class it is called on, as in Swift, and a class
meets a protocol requirement returning `Self`. It meets it through the protocol extension's
implementation only for a class-constrained protocol (otherwise implement it in the class).
`x as? Self`, `x is Self` and `x as! Self` in a class's methods check the dynamic class of
`self`, as Swift does.

**Why:** a class is an `Rc` to its storage, so a move is what Rust does with an `Rc`, and `copy`
is `Rc::clone`. A class with subclasses is a trait object (`Rc<dyn Animal__Class>`), and the
remaining parts of inheritance are being built on it. See [Classes](reference/classes.md) and
[the proposal](../design/proposals/class-inheritance.md).

### A class's `==` and `<` compare two values of the class

A class is `Equatable`, `Hashable` and `Comparable` as in Swift: through a `static func ==` and
`static func <` in the class or global ones, and `hash(into:)`. That `==` or `<` must take two
values of the class: a `==` or `<` between a class and another type, or a generic global one on
a class, is an error. (A `<` of a class that is not `Comparable` is an ordinary operator
function, and has none of these limits.)

**Why:** a class's `==` becomes Rust's `PartialEq` on the class's storage, and its `<` becomes
`PartialOrd`, which extends `PartialEq`. Each compares two values of one type. `Rc<C>`, an `Rc`
of any class of its hierarchy, `Set`, `Dictionary` and `sort()` all use these impls.

### An `ArraySlice` is a copy

`xs[2...]`, `dropFirst`, `prefix` and the other slicing operations return an `ArraySlice` that
keeps the base Array's indices, as in Swift, but owns a copy of its elements instead of sharing the
Array's storage. **Why:** sharing storage needs a reference count (copy-on-write); a RustySwift value
has one owner. `split` and `prefix(while:)`/`drop(while:)` still return Arrays.

### A lazy sequence is read once

`xs.lazy`, `(1...).lazy` and `sequence(first:next:)` give lazy sequences whose `map`, `filter`,
`compactMap`, `prefix` and `dropFirst` run their closures only when the elements are read, as in
Swift. Reading one (`Array(seq)`, `first(where:)`, `for … in`) consumes it, and reading it a second
time traps. To read the elements more than once, copy them into an Array first. **Why:** the
closures may capture mutable state, so the sequence cannot be copied.

### Shadowing protocol extension members need a known receiver type

When an extension of `Pet: Animal` and an extension of `Animal` both declare a member such as
`intro()`, the call is resolved statically from the receiver's type, as in Swift. When RustySwift cannot
tell that type (an element of a lazy sequence, the parameter of an `Optional.map` closure), it reports
`ambiguous use of 'intro'` instead of guessing; annotate the value's type. **Why:** the two members
are distinct Rust methods, and the choice must be made while lowering.

### Conditional conformances and defaults

A conditional `Equatable`/`Hashable` conformance (`extension Box: Equatable where T: Equatable`)
requires every type parameter to conform, not only the ones the `where` clause names. A protocol
extension with a `where` clause cannot give a default for a requirement of the protocol; it can add
new members. A type with a conditional `CustomStringConvertible` conformance prints its
`description` when the condition holds; otherwise it prints Rust's debug form of its fields
(`Stack { items: [Token { id: 1 }] }`), where Swift prints `Stack<Token>(items: [main.Token(id:
1)])`. **Why:** Rust derives bound every type parameter, and Rust has no specialization, so the
type cannot have both a conditional and a fallback printing impl.
An `extension Sequence` member that returns `Self`, called on a lazy sequence, reads that
sequence: the result is a lazy sequence of its remaining elements, and the original cannot be read
again. When an `extension Sequence` and an `extension Collection` both declare a member that is
`mutating`, `static`, or mentions `Self`, a call on a value whose type RustySwift cannot tell (an
element of a lazy sequence) picks the `Collection` one, and is an error if the value is not a
collection; other such members are chosen as in Swift. **Why:** a lazy sequence's closures may
capture state, so it cannot be copied without reading it, and the choice between the two members
is made while lowering, through Rust's method resolution.

### Class sequences inside generic containers

A class object that is a sequence can be stored in a field typed by a `Sequence`-constrained type
parameter (`let base: S`), but not inside an Array, Optional or tuple of that parameter
(`let all: [S]` given `[Bag]`); that is an error saying so. Store each object in its own field, or
pass `Array(object)`. **Why:** the object is wrapped (`ClassSeq`) where it meets the parameter, and
the wrapping does not reach into other values yet.

### Conformers of a protocol must be copyable

`any P` values are copied like other values, and so every type conforming to `P` must be
copyable: a struct or enum whose stored values can be copied, or a class. A struct holding an
`any P & Q` cannot be copied, so it cannot conform to a protocol used as
`any P`. **Why:** an `any P` is a box; copying it calls the copy of the value inside, which every
conforming type provides. Swift has the same `Copyable` requirement, but there compositions are
copyable too. (`any Error` values are copyable: they share the error.)

### Closure edge cases

Calling a stored closure from inside its own body (recursion through a stored closure) traps with
an exclusivity message. A value that cannot be copied (one holding an `any P & Q`) cannot be
captured by a closure that is created inside another closure and stored. **Why:** a stored closure is shared, and it is called
through a `RefCell`; its captures are copied each time the inner closure is created.

### Result builders are found by name

A closure gets a parameter's result builder when every function, method or initializer of the
callee's name whose labels fit the call marks that parameter with the same builder; Swift picks
the callee by type first. A `buildExpression` overload is chosen from the expression's type, so a
closure parameter whose type comes from a generic parameter may need an annotation
(`{ (p: Product) in p.name }`). `buildLimitedAvailability` is never called, as there is no
`if #available`. **Why:** the builder transform runs on the syntax tree before the lowering,
which has no type checker; rustc infers the types of the partial results. See
[Result builders](reference/declarations.md#result-builders).

### Local types

A type declared inside a function prints its qualified name as `main.Shape.Kind`. Swift prints
`main.(unknown context at $…).Shape.Kind`. A local type that uses a local variable of its function
gets rustc's "cannot find value" error; Swift says the declaration cannot close over the value.

### `String.Index` is an `Int`

String indices are character offsets, so an `Int` is accepted wherever Swift requires a
`String.Index`, and each index operation walks the string from the start. **Why:** it keeps the
index printable and comparable without a separate type. Every integer range on a `String` counts
characters. A range of Rust byte offsets (`UInt`, from `find`) slices by bytes only with an
explicit label (`line[bytes: at...]`); without it, it is a compile error. Text inside a tuple (`(name, n) < (other,
m)`) and in generic code (`T: Comparable` with `T = String`) is compared byte for byte, not
canonically.

### Collection indices

A `Set` or `Dictionary` index is an `Int`, the element's position in iteration order, and a
`ClosedRange`'s index is its element. A collection's `Index` must be copyable; a struct of copyable
values is. Algorithms
such as `map`, `filter`, `reversed()` and `prefix(_:)` on a collection return an Array, not a lazy
view or a `SubSequence`. A range subscript on the program's own collection (`ring[2..<5]`) and
its `SubSequence` are a `Slice` that copies the elements it covers and keeps the base's
indices. An `any Collection<T>` value is a copy of the elements in an Array, and an
`any Sequence<T>` is a type-erased sequence. **Why:** the runtime's `Collection` trait gives one
index type per collection, and Arrays are the one result type the rest of the language already
handles.

### Rust's std instead of Foundation

`import Foundation` is ignored. The standard library is Rust's std: files, IO, processes, time,
threads and collections beyond the core ones are std's, with Rust names. The core types (`String`,
`Array`, `Dictionary`, `Set`, `Optional`) keep Swift's names and members. Foundation's string
APIs (`CharacterSet`, `trimmingCharacters(in:)`, `String(format:)` and the rest) are not available;
[Coming from Foundation](reference/strings.md#coming-from-foundation) lists their std
replacements. **Why:** RustySwift compiles to Rust
without Apple's frameworks, and re-creating Foundation would duplicate std
([#427](https://github.com/satishbabariya/rustyswift/issues/427)).

### Statics and inferred types

A `static let` whose value is not a constant expression is evaluated each time it is used, not
once (the same result for a pure initializer). A stored property written without a type needs an
initializer whose type RustySwift can work out; otherwise annotate it. A `do` whose `catch` clauses
are all catch-alls catches a typed error only when every `try` in its body calls a function
declared `throws(E)` with the same `E`; a `throw` in the body makes it catch `any Error`.

A library's `public let` is checked on each access like a variable, even when its value is a
literal. A client can use a library type's `public static var` only when its type can be told from
the initializer as written (a literal, a type's initializer) or from an annotation; annotate it in
the library otherwise.

### Async code runs on one thread, in a fixed order

`async` functions, `await`, tasks, `async let`, task groups and actors work as in Swift (see
[Concurrency](reference/concurrency.md)). By default the program runs on a single-threaded
executor that is part of the RustySwift runtime (with `--threads N` it runs on several threads
instead, and the points about order below no longer hold; see
[Running tasks on several threads](reference/concurrency.md#running-tasks-on-several-threads)):

- Ready tasks run in the order they became ready, and a task gives up the thread only at an
  `await` that suspends. Every run of a program therefore prints the same output. Swift makes
  no such promise; code that relies on it is not portable.
- A `Task.sleep` ends only when no task is ready to run, and sleepers wake in deadline order,
  ties in the order they started sleeping. A task that never suspends delays every sleeper.
- When every task is waiting and nothing (no timer, no other task) can wake one, the program
  traps with `Fatal error: all tasks are suspended; nothing can resume them`. Swift would hang.
- A class that conforms to `Sendable` is checked with Swift 6's rules and messages (Swift 5 only
  warns): it must be `final`, and its stored properties `let`s of Sendable types. A
  `T: Sendable` constraint accepts value types of Sendable values, Sendable classes and
  actors, and a `@Sendable` closure cannot mutate what it captured or capture a non-Sendable
  value. On the default executor nothing crosses a thread, so `Sendable` changes what compiles,
  not what runs ([Sendable](reference/concurrency.md#sendable)); with `--threads N` it decides
  which tasks run in parallel. `@Sendable` on an `async` function type
  changes nothing yet.
- A task body owns what it captures, like any escaping closure: write `copy x` inside it to
  give the task its own copy and keep using `x` outside. Mutating a captured `var` is an error,
  as in Swift 6. Changing a property of a captured class object is not: the task shares the
  object.
- A throwing task's error can be read once (`try await task.value`); reading it again traps.
- An `async let` that is never awaited is cancelled when its scope ends, but the scope does not
  wait for it to finish.
- An actor is shared between tasks like any class reference: `let a = copy account` before
  `Task { await a.deposit(1) }`, because a task body owns what it captures.
- `@MainActor` and the program's own global actors are checked at compile time, with Swift's
  messages. At run time they change nothing on the default executor, since every task runs on
  the main thread (with `--threads N`, a global actor's code runs on the main thread). A global
  actor's own members, which are isolated to that actor instance, are not checked. Overloads
  that differ in isolation are told apart by their labels, then by the types of the arguments
  the compiler knows; where those do not decide, the first one declared is checked.
- Task group results arrive in the order the children finish, which here is the same on every
  run; in Swift it is not, so portable code should not depend on it.
- An `@escaping` async closure parameter may be stored or shared, and its calls may overlap, so
  it cannot mutate what it captured (Swift allows that for a closure that is not `@Sendable`).
  Each task that calls it holds its own reference.
- A stored async closure that changes a variable it captured holds that variable for the whole
  call, so two calls that overlap (in two tasks, across an `await`) trap. Swift 6 rejects
  calling such a closure from two tasks.
- `copy x` inside an escaping closure (not only a task body) gives the closure its own copy when
  the closure is created, so `x` stays usable afterwards.
- `for await` over a concrete type checks the `AsyncSequence` conformance by shape: it calls
  `makeAsyncIterator()` and `next()` directly. Over a generic `S: AsyncSequence`, `next()` always
  throws, as in Swift 5, so the loop is `for try await`. `any AsyncSequence` is not supported.
  The `AsyncSequence` operators (`map`, `filter`, …) take synchronous closures only, and the
  sequence one returns is typed `AsyncOps<T>` (Swift's `AsyncMapSequence<Base, T>` & co.).
  A continuation that is never resumed ends in the deadlock trap rather than a leak warning.
- An `AsyncStream` and its continuation are Swift's, with buffering policies, `yield`'s result
  and `onTermination`. The differences:
  - A buffering policy is written in the call that makes the stream, not passed in a variable.
  - Dropping the last copy of a stream's continuation finishes the stream (`onTermination` gets
    `.finished`).
  - A stream is cancelled when the last copy of it and of its iterator is dropped. A stream
    passed to a function is dropped when that function is done with it, which can be earlier
    than Swift releases it.
  - When the consuming task is cancelled, `onTermination` gets `.cancelled` when that task next
    runs, not inside `cancel()`.

### Conditional compilation follows the Rust target

`#if` works as in Swift ([Conditional compilation](reference/statements.md#conditional-compilation-if)),
with these differences:

- `os(…)`, `arch(…)`, `_endian(…)`, `_pointerBitWidth(…)` and `targetEnvironment(…)` describe the
  Rust target being compiled for (`--target`), in Swift's names: `aarch64` is `arm64`, `x86` is
  `i386`, an Apple simulator target is `targetEnvironment(simulator)`.
- `DEBUG` is set in a debug build (no `-O`: `rustyswift build`, `run` and `test` without
  `--release`), with no build setting to write; swiftc sets it only when SwiftPM or Xcode pass `-D DEBUG`.
- `swift(…)` compares with 5.10 (Swift 6 compilers' default language mode, Swift 5) and
  `compiler(…)` with 6.0.
- `canImport(…)` is true for Rust's standard crates (`std`, `core`, `alloc`, and any path in them,
  which is not checked further), `Swift`, the crates passed with `--extern` (and so a package's
  dependencies and `--deps` crates), and libraries in a `-L` directory. It is false for Apple
  modules such as `Foundation`; a `_version:` argument is accepted and not checked.
- `hasFeature(…)` is always false (there are no upcoming-feature flags), and `hasAttribute(…)` is
  true for the Swift attributes RustySwift accepts.
- An unknown name in `os(…)`, `arch(…)` or `targetEnvironment(…)` is a warning, with a
  suggestion; Swift 6 compilers accept it silently.
- An `operator` or `precedencegroup` declaration inside an inactive branch still declares its
  operator's precedence.
- `rustyswiftc -D NAME` sets a condition (`-DNAME` too); `-D warnings` and a lint name with `-` or
  `::` stay rustc's `--deny`. A package manifest has no build settings, so a package's
  conditions come from the command line (`rustyswift build -D NAME`), for the root module only.

### Key paths

Key paths work as functions and as values (`KeyPath`, `WritableKeyPath`,
`ReferenceWritableKeyPath`, `x[keyPath:]`, `appending(path:)`: see
[Expressions](reference/expressions.md#key-paths)), with these differences:

- `PartialKeyPath` and `AnyKeyPath` are not supported: they read a value as `Any`.
- A key path's `description` is `\Root.components` for every path (`\Dog.tricks`,
  `\[Int].[0]`, `\Person.scores["math"]`). Swift prints that for stored properties of structs,
  tuples and `.self`, but `<computed 0x… (Type)>` for class properties, computed properties and
  subscripts. `type(of:)` of a key path prints `_`.
- Two key paths are equal (and hash alike) when their root types and components are, as written,
  with a subscript's arguments compared by their `debugDescription`. `==` compares key paths of
  the same `Root` and `Value` types.
- Writing through a key path replaces the whole value: a change below it
  (`p[keyPath: kp].append(x)`, `p[keyPath: kp] += 1`) reads the value, changes it and writes it
  back, as for a computed property with a setter.
- A key path literal passed as an argument where the parameter's type is not known to be a key
  path (a generic `T`, a Rust function) is a function, as when a function is expected.
- Whether a literal is writable is decided from what the compiler knows of each component; a
  component it cannot see (a member of a Rust type, a protocol requirement) makes the path
  read-only.

### Exhaustiveness and other errors come from rustc

Diagnostics are rustc's, rewritten into Swift terms; their wording differs from swiftc's. See the
[diagnostics guide](reference/diagnostics.md). Two examples:

- An unused `let x = 1` is reported as "immutable value 'x' was never used". Swift says
  "initialization of immutable value 'x' was never used".
- A binding inside a `var (p, q)` tuple pattern is called an immutable value rather than a
  variable.
- A `do` over a `throws(E)` body whose `catch .a`, `catch .b` clauses cover every case of `E`
  compiles without a final `catch`, because rustc checks the match for exhaustiveness. Swift
  requires the catch-all ("the enclosing catch is not exhaustive"); write one, or switch over
  `error` in a single `catch`, to keep the program valid Swift.
- A binding whose name also appears in another condition of the same `if`/`guard` or in a
  `where` clause counts as read, even when that occurrence is a different binding (a shorthand
  `if let x`, or a closure parameter that shadows it), so it gets no unused-value warning.

## Part 2: not implemented yet

| feature | status | issue |
|---|---|---|
| `@unchecked Sendable` classes; `weak`/`unowned` references to a `Sendable` class, and one as `AnyObject`, conforming to a class-constrained protocol or to `Error`; actors as `Sendable`; `@Sendable` `async` function types (`Sendable` classes and synchronous `@Sendable` closures work: [Sendable](reference/concurrency.md#sendable)) | designed in [multi-threaded concurrency](../design/proposals/multithreaded-concurrency.md) | [#7](https://github.com/satishbabariya/rustyswift/issues/7), [#59](https://github.com/satishbabariya/rustyswift/issues/59) |
| a global `@TaskLocal var` or a library's `public` one (task-local `static var`s work), multi-threaded execution | not yet; what works is in [Concurrency](reference/concurrency.md) | |
| binary module interfaces, library evolution, package registries | planned; a library's interface is its public source | [#10](https://github.com/satishbabariya/rustyswift/issues/10) |
| macro declarations (Rust macros can be called, `#vec(…)`) | not planned for v1 | |
| a generic `enum` without cases (write a generic result builder as a `struct`) | not yet | |
| `willSet`/`didSet` on a property with a wrapper; a capture list naming a wrapped local (`{ [count] in … }`); a property wrapper with more than one generic parameter (wrappers on properties, statics, locals and globals work: [Property wrappers](reference/declarations.md#property-wrappers)) | not yet | |
| `defer` running on a trap | not planned: a trap stops the program | |
| `String(format:)` | removed; use `"\(x, format: ".2")"` (Rust's format spec) | [#427](https://github.com/satishbabariya/rustyswift/issues/427) |
| generic code comparing `String`s canonically (`T: Equatable`, `T = String`) | not decided | |
| a protocol requirement that is a generic subscript; two subscripts with the same index types that differ only in labels | not decided | |
| printing a value of a generic type's parameter in a protocol requirement's implementation or in `description` (other methods and generic functions can) | needs `T: CustomStringConvertible` for now | [#233](https://github.com/satishbabariya/rustyswift/issues/233) |

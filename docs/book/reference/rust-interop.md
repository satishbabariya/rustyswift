# Rust interop

RustySwift compiles to the same rustc AST that Rust source would produce, so RustySwift code and Rust code
meet at the level of types and traits, not through a foreign-function interface. This chapter is
about what works **today**. Crates from crates.io work through an interim, Cargo-based setup
([Using Rust crates](#using-rust-crates)), also from a package's `rustyswift.toml`; RustySwift libraries
are covered in [Modules, access control and packages](modules.md). A stable library ABI is not
planned (Rust has none).

## Every RustySwift type is a Rust type

`[Int]` is a `Vec<i64>`, `String` is `std::string::String`, `T?` is `Option<T>`, a `struct` is a
Rust struct, and a `protocol` is a trait. See [Types](types.md) for the full table. There is no
conversion and no wrapper at the boundary.

## Calling Rust methods

A Swift-named method (`count`, `append`, `map`, `contains`, …) is provided by the runtime. Every
other method of the underlying Rust type can be called with its Rust name and Rust semantics:

```swift
let xs = [3, 1, 2]
print(xs.len(), xs.is_empty(), xs.iter().rev().count())
let total: Int = xs.iter().sum()
print(total)

let s = "  Hello  "
print(s.len(), s.trim(), s.trim().to_lowercase())
```

```output
3 false 3
6
9 Hello hello
```

When a Swift name and a Rust name collide, the Swift meaning wins. For example, `map`, `filter` and
`count` on a Rust iterator are the runtime's eager Swift versions, which return arrays, not lazy
Rust adapters.

## Naming Rust types

A dotted path in a type position names a Rust type: `std.collections.BTreeMap<String, Int>` is
`std::collections::BTreeMap<String, i64>`. A `typealias` gives it a short name, and the alias can
then be used to call associated functions (`SortedSet.new()`) or as a constructor
(`SortedMap()` calls `new()`):

```swift
typealias SortedMap = std.collections.BTreeMap<String, Int>
typealias SortedSet = std.collections.BTreeSet<Int>
typealias Deque = std.collections.VecDeque<Int>

var stock = SortedMap()
stock.insert("pear", 3)
stock.insert("apple", 5)
for (fruit, n) in stock.iter() {
    print(fruit, n)
}

var seen = SortedSet.new()
seen.insert(3)
seen.insert(1)
print(seen.iter().next()!)

var q = Deque()
q.push_back(1)
q.push_front(0)
print(q.pop_front()!, q.len())
```

```output
apple 5
pear 3
1
0 1
```

The path can also be written in an expression, with or without generic arguments. Called with no
arguments, a Rust type is its `new()`; a generic Rust function takes its type arguments the same
way (Rust's turbofish, `channel::<Int>()`):

```swift
var stock = std.collections.BTreeMap<String, Int>()
stock.insert("pear", 3)
var q = std.collections.VecDeque<Int>.new()
q.push_back(1)
let (tx, rx) = std.sync.mpsc.channel<String>()
tx.send("ready").unwrap()
print(stock.len(), q.len(), rx.recv().unwrap())
```

```output
1 1 ready
```

`import` brings a std module's items into the file's scope, so they need no path:
`import std.collections` imports every public item of `std::collections`, and
`import std.collections.BTreeMap` imports one item. Importing a trait (`import std.io.Read`) makes
its methods callable. A path of two segments (`std.fs`) is always a module; a longer path is a
module when it is one of std's nested modules (`std.sync.mpsc`, `std.collections.hash_map`, …)
and one item otherwise.

```swift
import std.collections
import std.cmp

var stock = BTreeMap<String, Int>()
stock.insert("pear", 3)
stock.insert("apple", 5)
var q = VecDeque<Int>.new()
q.push_back(1)
print(stock.len(), q.len(), max(2, 7), std.cmp.max(2, 7))
```

```output
2 1 7 7
```

An imported module's own name names it too: after `import std.fs`, `fs.read_to_string(path)` and
the type `fs.File` need no `std.` in front (`import std.sync.mpsc` gives `mpsc.channel()`).

A value of a std type that is not one of Swift's core types (`BTreeMap`, `VecDeque`,
`mpsc.Receiver`) has Rust's methods only, under their Rust names, even where the runtime gives a
core type a Swift method of the same name: `remove`, `contains`, `keys` and `values` of a
`BTreeMap` are Rust's. A stored property can take its type from such a construction
(`var byName = BTreeMap<String, Int>()`). A string literal passed to `Path.new`, `PathBuf.from`,
`File.open` or `Command.new`, or to `expect` on a Rust `Option` or `Result`, is a Rust `&str`.

```swift
import std.fs
import std.collections

struct Index {
    var byName = BTreeMap<String, Int>()
}
var ix = Index()
ix.byName.insert("b", 2)
ix.byName.insert("a", 1)
print(ix.byName.remove(borrow "b"), ix.byName.keys().count())
print(fs.read_to_string("/no/such/file").is_err())
```

```output
Optional(2) 1
true
```

Rust has values that refer to another value through `Deref`/`DerefMut`, such as a
`MutexGuard`, a `RefCell`'s `RefMut`, or the `&mut V` that `entry(k).or_insert(v)` returns.
Method calls go through them by themselves. To read or assign the value itself, write `.pointee`,
which is Swift's name for the value a pointer refers to (Rust's `*guard`). Assigning to the result
of a call assigns through the reference it returns, because a call has no other place to
assign to:

```swift
let counter = std.sync.Mutex.new(0)
var guard_ = counter.lock().unwrap()
guard_.pointee += 1
print(guard_.pointee)
drop(guard_)

var counts: std.collections.HashMap<String, Int> = std.collections.HashMap.new()
for word in ["a", "b", "a"] {
    counts.entry(word).or_insert(0) += 1
}
print(counts.get(borrow "a").copied()!, counter.lock().unwrap().pointee)
```

```output
1
2 1
```

Swift's core names win over imported ones: after `import std.cmp`, `max` is still Swift's
`max`, and `Result`, `Error` and `String` always mean the Swift types. The std item with that name
stays reachable by its path (`std.cmp.max`, `std.io.Result<T>`, `std.io.Error`). Importing such an
item by name is an error:

```swift,fail
import std.mem.swap
```

```error
`swap` is a Swift core name; call `std.mem.swap` by its path instead
```

The core names are the built-in types, the standard protocols, and the free functions `abs`,
`assert`, `ceil`, `fatalError`, `floor`, `max`, `min`, `pow`, `precondition`, `readLine`, `sqrt`,
`swap` and `zip`, plus `CommandLine.arguments` and `CommandLine.argc`. The program's own declarations win over both.

A path also works in an expression: a dotted name whose first part is `std`, `core`, `alloc` or an
imported crate, and is not a local, type or function of the program, is a Rust path. Rust
functions have no argument labels, so a call by path takes none.

```swift
let m = std.cmp.max(3, 4)
var a = 1
var b = 2
std.mem.swap(&a, &b)
print(m, a, b, std.f64.consts.PI > 3.14)
```

```output
4 2 1 true
```

```swift,fail
print(std.cmp.max(a: 3, b: 4))
```

```error
functions of Rust crates take no argument labels; remove `a:`
```

## Rust traits as constraints

A Rust trait can be used as a generic constraint by its path:

```swift
func debugText<T: std.fmt.Debug>(_ x: T) -> String {
    "\(x)"
}
print(debugText([1, 2]))
```

```output
[1, 2]
```

A parameter constrained by a Rust trait stands for Rust types, which are rarely copyable (a reader,
a lock, a file), so it is not implicitly `Copyable` the way a Swift generic parameter is: a
`BufReader`, a `StdinLock` or a `Cursor` can be passed to it. Add `& std.clone.Clone` to copy one.
`enumerated()` on such an iterator reads it once:

```swift
import std.io
import std.io.BufRead

func numbered<R: BufRead>(_ reader: R) throws -> [String] {
    var out: [String] = []
    for (i, line) in reader.lines().enumerated() {
        out.append("\(i + 1) \(try line)")
    }
    return out
}
print(try numbered(io.Cursor.new("a\nb\n")))
```

```output
["1 a", "2 b"]
```

## Fields of Rust values

A value of a Rust type has Rust's methods, called with parentheses, so a member read without them
is one of its public fields. The compiler needs the value's type for that. It knows what the
common std calls return: a `Command`'s `output()` under `try` is an `Output`,
`Instant.now().elapsed()` a `Duration`, `map.get(k)` an optional of the map's value type, and
`map.entry(k).or_insert(v)` its value. A labeled tuple used as a type argument keeps its labels
when its values come back from such calls. For other calls, give the value its type
(`let out: Output = …`).

```swift
import std.collections.HashMap
import std.process.Command

let out = try Command.new("echo").arg("hi").output()
print(out.status.success(), String.from_utf8_lossy(borrow out.stdout).trim_end())

var byExt = HashMap<String, (count: Int, bytes: Int)>()
for (ext, size) in [("md", 10), ("swift", 4), ("md", 5)] {
    let tally = byExt.entry(ext).or_insert((count: 0, bytes: 0))
    tally.count += 1
    tally.bytes += size
}
if let md = byExt.get("md") {
    print(md.count, md.bytes)
}
```

```output
true hi
2 15
```

An element of a Rust collection (`for k in names.iter()`) is a borrow already. Passed to a Rust
function that takes a reference (`map.get(k)`), it is passed on as it is; `copy k` copies it.

## Derives

`@derive(…)` passes Rust's built-in derives through to a struct or enum. RustySwift already derives
`Clone` (and `Debug` when it can) for every type without a function-typed field, plus whatever the
declared protocols imply (`Equatable` → `PartialEq`, …). `@derive` adds the rest:

```swift
@derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)
struct Version {
    var major: Int
    var minor: Int
}

var versions = [Version(major: 1, minor: 2), Version(major: 1, minor: 0)]
versions.sort()
print(versions[0].minor, versions[0] < versions[1])
```

```output
0 true
```

Derives from procedural-macro crates, such as serde's `Serialize`, work too, once the crate is
imported; see the next section.

## Using Rust crates

RustySwift has no package manager yet. In the meantime, a program uses crates from crates.io through an
ordinary Cargo package that lists them as dependencies, and `rustyswift` builds that package with the
compiler's own toolchain. Crates have to come from the exact rustc that `rustyswiftc` links, so a
crate built by a different Rust version cannot be loaded.

Create the package once, next to your program:

```console
$ cargo new --lib deps
$ cargo add --manifest-path deps/Cargo.toml serde --features derive
$ cargo add --manifest-path deps/Cargo.toml serde_json
```

Then pass it with `--deps` (to `rustyswift run`, `rustyswift build` or `rustyswift test`, before the file):

```console
$ rustyswift run --deps deps points.swift
{"x":1,"y":2}
Point(x: 1, y: 2) true
```

`--deps` runs `cargo build` on the package and makes each of its direct dependencies importable.
The first run downloads and compiles them; later runs reuse Cargo's build. A crate you built
yourself with the same toolchain can be passed directly with `--extern name=path/to/libname.rlib`
(and `-L dependency=<dir>` for its own dependencies); `rustyswiftc` accepts the same flags.

`import` brings a crate's names into scope, as it does for a Swift module: `import serde` makes
every public name of `serde` visible (including its `Serialize` and `Deserialize` derives), and
`import serde_json.to_string` imports a single item. Without an import, a crate's items are
reached by path: `serde_json.to_string(p)`. An `import` of something that is neither a
crate passed to the compiler nor `std` or `core` (`import Foundation`) is still accepted and
ignored.

This program round-trips a struct through JSON. Because it needs crates, the doc tests skip it;
`tests/interop/run.sh` compiles and runs the same code:

```swift,ignore
import serde
import serde_json.to_string
import serde_json.from_str

@derive(Serialize, Deserialize, PartialEq)
struct Point {
    var x: Int
    var y: Int
}

let p = Point(x: 1, y: 2)
let json = to_string(p).unwrap()
print(json)
let back: Point = from_str(json).unwrap()
print(back, back == p)
```

`to_string` and `from_str` are Rust functions, so they take Rust references (`&T`, `&str`) and
return a Rust `Result`. An argument passed where a Rust function or method takes a reference is
lent to it: `to_string(p)` lends `p`, a string literal passed to a Rust function (called by path or
imported by name) is a Rust `&str`, and a `String` passed where the function takes `&str`,
`&String` or a pattern is lent to it, so `from_str("{\"x\":1}")` and `from_str(json)` need no
`borrow` either. The same goes for a `PathBuf` passed to `HashSet<PathBuf>.contains`, a `[UInt8]`
passed to `std.str.from_utf8`, or a Swift Array passed where a `&[T]` is taken. RustySwift does
not know a Rust function's parameter types when it lowers a call; it learns which arguments need
a borrow from rustc's type check, and checks the program a second time with them borrowed. A
callee that takes the value itself (`names.push(name)`) still gets it by value, and writing
`borrow p` is always allowed. A parameter of type `&mut T` takes a Swift `inout` argument:
`file.read_to_string(&buf)`. The result is a Rust `Result`; `.unwrap()` traps on an error, and a `switch` over `.success`/`.failure`
handles it. Enums with payloads, optionals, arrays and generic structs serialize the way serde
does for the equivalent Rust types; enum cases keep their Swift names (`{"circle":{…}}`).

An `indirect` enum stores its recursive payloads as shared `Rc`s, so deriving serde's `Serialize` or
`Deserialize` for one needs serde's `rc` feature (`features = ["derive", "rc"]` in the package's
`Cargo.toml`).

A derive's errors point into the RustySwift source. Here `Secret` does not implement `Serialize`
(`tests/interop/serde_missing_conformance.swift`):

```swift,ignore
import serde

struct Secret {
    var key: String
}

@derive(Serialize)
struct Account {
    var name: String
    var secret: Secret
}
```

```text
error[E0277]: type `Secret` does not conform to protocol `serde.Serialize`
  --> account.swift:7:1
   |
 7 | / @derive(Serialize)
 8 | | struct Account {
 9 | |     var name: String
10 | |     var secret: Secret
   | |     ------------------ required by this call
11 | | }
   | |_^ unsatisfied protocol requirement
```

### `Codable`

When the package depends on serde, `Codable` (and `Encodable`, `Decodable`) is synthesized by
serde's derives. There is no `JSONEncoder`: JSON is serde_json's, called as a crate, and its errors
are thrown. This sample needs crates too (`tests/interop/codable_roundtrip.swift` runs it):

```swift,ignore
import serde_json

enum Role: String, Codable {
    case admin
    case guest = "visitor"
}

struct User: Codable {
    var userName: String
    var role: Role
    var email: String?

    enum CodingKeys: String, CodingKey {
        case userName = "user_name"
        case role
        case email
    }
}

func load(_ text: String) throws -> User {
    try serde_json.from_str(text)
}

let json = try serde_json.to_string(User(userName: "ann", role: .guest, email: nil))
print(json)                                  // {"user_name":"ann","role":"visitor"}
print(try load(json).role == .guest)         // true
```

- A conformance in an extension (`extension User: Codable {}`) works too. Nested types,
  optionals, arrays, sets and dictionaries are coded as serde codes `Option`, `Vec`, `HashSet`
  and `HashMap`.
- A `nil` optional is left out of the output, and a missing key decodes as `nil`, as in Swift.
- A raw-value enum is coded as its raw value. A value with no matching case is Swift's error:
  "Cannot initialize Role from invalid String value owner".
- `CodingKeys` renames properties. A stored property without a key is skipped, and decoding
  gives it its default value.
- `T: Codable`, `T: Encodable` and `T: Decodable` are serde's traits as constraints, so a generic
  function can encode or decode.
- serde's own attributes (`@serde(rename_all: …)`, `@serde(default)`) can be added to a
  `Codable` type.
- A custom `encode(to:)` or `init(from:)` is an error, and so is a `Codable` class. Without serde,
  `Codable` is accepted and does nothing.

See [Differences from Swift](../differences-from-swift.md#codable-is-serde) for how the JSON
differs from `JSONEncoder`'s.

## Rust macros

A Rust macro is called with Swift's macro syntax: `#` directly followed by its name, then its
arguments in parentheses. `#name(…)` calls a macro in scope (all of std's: `vec`, `format`,
`write`, `writeln`, `println`, `assert_eq`, `matches`, `env`, `concat`, `include_str`, …);
`#path.name(…)` calls one by its path, as `#std.vec(…)` or a crate's `#serde_json.json(…)`. rustc
expands the macro, so it is Rust's `vec![…]` or `writeln!(…)` exactly.

```swift
import std.fmt.Write

let v = #vec(10, 20, 30)
#assert_eq(v.count, 3)
var out = String()
_ = #writeln(&out, "{:>5}|{:<5}|", v[0], "ab")
_ = #write(out, "{:?}", v)
print(out)
let name = "World"
#println("Hello, {name}! {n:03}", n: v.count)
print(#format("{:.2}", 3.14159), #matches(v.first, case .some(1...10)))
print(#concat("rusty", "swift", 1), #line)
```

```output
   10|ab   |
[10, 20, 30]
Hello, World! 003
3.14 true
rustyswift1 12
```

Each argument is a Swift expression, typed and lowered as it would be anywhere else, and the
macro gets the tokens of the Rust expression it became:

- A string literal is a Rust string literal (`&str`), as written: format strings, `#env("HOME")`,
  `#include_str("data.txt")`, `#concat("a", "b")`.
- Other literals keep Swift's default types: `#vec(1, 2, 3)` is an `[Int]`.
- A label is Rust's named argument: `#format("{a}-{b}", a: x, b: y)` is
  `format!("{a}-{b}", a = x, b = y)`. A format string can also name a variable, `"{name}"`.
- A variable or a property is passed as the place, not a copy: the macro borrows it
  (`#assert_eq(s, "x")`, `#write(out, …)`) or moves it (`#vec(s)`) by Rust's rules; `copy s` passes
  a copy, and `&out` a mutable borrow.
- `case <pattern>` is a Swift pattern, for a macro that takes one: `#matches(x, case .some(1...9))`.

`write!` and `writeln!` return Rust's `fmt::Result`, which rustc warns about when it is unused;
`_ =` discards it, and `try` passes it on in a throwing function. Writing to a `String` needs
`import std.fmt.Write`, as in Rust.

A crate's exported macros are called by path, or by name after an `import`:

```swift,ignore
import serde
import serde_json.json

@derive(Serialize)
struct Point {
    var x: Int
    var y: Int
}

let v = #serde_json.json(Point(x: 1, y: 2))
print(v.to_string(), #json([1, 2, 3]))
```

```text
{"x":1,"y":2} [1,2,3]
```

Swift's own forms are not Rust macros and keep their meaning: `#line`, `#column`, `#file`,
`#filePath`, `#fileID` and `#function` are the source position and the enclosing declaration's
name (`greet(name:)`), `#warning("…")` and `#error("…")` report at compile time. Rust's `line!()` is
`#std.line()`. `#if` is conditional compilation ([Statements](statements.md#conditional-compilation-if)). `#available`, `#selector`, `#keyPath`, `#Preview` and the other Swift forms
that need Apple's platforms or Swift's macro plugins are errors. A RustySwift program cannot
declare a macro, and an item macro (`macro_rules!`, `thread_local!`) cannot be called: a macro's
arguments are Swift expressions. `vec![x; n]` is `Array(repeating: x, count: n)`.

A macro that does not exist is rustc's error, in Swift spelling:

```swift,fail
#nosuch(1)
```

```error
cannot find Rust macro `#nosuch` in this scope
```

## Attributes

An attribute that is not one of Swift's own is passed to Rust as an attribute, with its arguments
translated:

| RustySwift | Rust |
|---|---|
| `@must_use` | `#[must_use]` |
| `@serde(default)` | `#[serde(default)]` |
| `@serde(rename: "id")` | `#[serde(rename = "id")]` |
| `@serde(skip_serializing_if: "Option::is_none")` | `#[serde(skip_serializing_if = "Option::is_none")]` |
| `@serde(tag: "type", rename_all: "snake_case")` | `#[serde(tag = "type", rename_all = "snake_case")]` |
| `@cfg(not(test))` | `#[cfg(not(test))]` |
| `@derive_hello.traced("label")` | `#[derive_hello::traced("label")]` |
| `@tokio.main` | `#[tokio::main]` |
| `@inlinable`, `@inline(__always)` | `#[inline]`, `#[inline(always)]` |

A label `name: value` becomes `name = value`, a dotted name becomes a `::` path, and literals
(strings, integers, floats, `true`/`false`) and nested `name(…)` lists are copied as they are.
Swift attributes without a Rust meaning (`@discardableResult`, `@available`, `@objc`, `@frozen`,
…) are accepted and ignored. `@MainActor` and the program's global actors are not passed to
rustc: they are checked (see [Concurrency](concurrency.md#global-actors)).

Rust attributes go on functions, methods, initializers, structs, enums, enum cases and stored
properties of structs (a computed property takes only `@inlinable` and `@inline(…)`, which apply
to its getter and setter), so derive helper attributes such as serde's work:

```swift,ignore
import serde

@derive(Serialize, Deserialize)
@serde(rename_all: "camelCase")
struct User {
    var userName: String
    @serde(rename: "id")
    var userId: Int
    @serde(default)
    var nickName: String
}

@derive(Serialize)
@serde(tag: "type")
enum Event {
    @serde(rename: "start")
    case started(at: Int)
    case stopped
}
```

Attribute macros from a crate work the same way (`@tokio.main`, or `@traced` after
`import derive_hello`), and their errors point into the RustySwift source. A Rust attribute on a class,
a property of a class, an extension, a protocol, a type alias or a top-level variable is an error:
RustySwift lowers those to several Rust items, so there is no one item to put it on. An unknown
attribute is rustc's error: ``cannot find attribute `no_such_attribute` in this scope``.

## Using RustySwift code from Rust

`rustyswiftc` accepts rustc's flags, so it can build a library:

```console
$ rustyswiftc mylib.swift --crate-type lib --crate-name mylib -o libmylib.rlib
```

A Rust crate can then link it with `--extern mylib=libmylib.rlib` (plus `-L` for the directory of
`librustyswift_rt.rlib`, and for the directory of `librustyswift_core.rlib`, which
`rustyswiftc --build-core` prints) and call its items. Function names include the argument labels, so
`public func greet(person name: String)` is `mylib::greet__person` in Rust (and an unlabeled
`drop(_:)` is `ts_drop`, so that it does not collide with `Drop::drop`; so are the other names of
the std traits' methods, such as `clone()`, `eq(_:)`, `hash()` and `into()`, and computed
properties of those names). This mangling is an
implementation detail, not a stable interface yet. Only `public` declarations, and the `public`
members of public types, are visible outside the crate (see
[access control](modules.md#access-control)); another RustySwift module imports the library with
`import mylib` (see [Libraries](modules.md#libraries)).

## What is not there yet

- A package registry: crates come from a Cargo package passed with `--deps` (or named in a
  package's `rustyswift.toml`).
- Lifetimes, `unsafe`, and raw pointers; declaring a macro, and calling an item macro.
- Automatic mutable borrows for Rust functions that take `&mut T`: pass the argument `inout`, `&x`.
- Rust attributes on classes, extensions, protocols and type aliases.

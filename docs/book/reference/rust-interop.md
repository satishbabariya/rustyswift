# Rust interop

tswift compiles to the same rustc AST that Rust source would produce, so tswift code and Rust code
meet at the level of types and traits, not through a foreign-function interface. This chapter is
about what works **today**. Crates from crates.io work through an interim, Cargo-based setup
([Using Rust crates](#using-rust-crates)), also from a package's `tswift.toml`; tswift libraries
are covered in [Modules, access control and packages](modules.md). A stable library ABI is not
planned (Rust has none).

## Every tswift type is a Rust type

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

Paths are only understood in type positions. An expression path such as `std.cmp.max(1, 2)` or
`std.mem.swap(&a, &b)` is not supported yet.

```swift,fail
let m = std.cmp.max(3, 4)
```

```error
cannot find value `std` in this scope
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

## Derives

`@derive(…)` passes Rust's built-in derives through to a struct or enum. tswift already derives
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

tswift has no package manager yet. In the meantime, a program uses crates from crates.io through an
ordinary Cargo package that lists them as dependencies, and `tswift` builds that package with the
compiler's own toolchain. Crates have to come from the exact rustc that `tswiftc` links, so a
crate built by a different Rust version cannot be loaded.

Create the package once, next to your program:

```console
$ cargo new --lib deps
$ cargo add --manifest-path deps/Cargo.toml serde --features derive
$ cargo add --manifest-path deps/Cargo.toml serde_json
```

Then pass it with `--deps` (to `tswift run`, `tswift build` or `tswift test`, before the file):

```console
$ tswift run --deps deps points.tswift
{"x":1,"y":2}
Point(x: 1, y: 2) true
```

`--deps` runs `cargo build` on the package and makes each of its direct dependencies importable.
The first run downloads and compiles them; later runs reuse Cargo's build. A crate you built
yourself with the same toolchain can be passed directly with `--extern name=path/to/libname.rlib`
(and `-L dependency=<dir>` for its own dependencies); `tswiftc` accepts the same flags.

`import` brings a crate's names into scope, as it does for a Swift module: `import serde` makes
every public name of `serde` visible (including its `Serialize` and `Deserialize` derives), and
`import serde_json.to_string` imports a single item. An `import` of something that is not a crate
passed to the compiler (`import Foundation`) is still accepted and ignored.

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
let json = to_string(borrow p).unwrap()
print(json)
let back: Point = from_str(borrow json).unwrap()
print(back, back == p)
```

`to_string` and `from_str` are Rust functions, so they take Rust references (`borrow p`) and
return a Rust `Result`; `.unwrap()` traps on an error, and a `switch` over `.success`/`.failure`
handles it. Enums with payloads, optionals, arrays and generic structs serialize the way serde
does for the equivalent Rust types; enum cases keep their Swift names (`{"circle":{…}}`).

A derive's errors point into the tswift source. Here `Secret` does not implement `Serialize`
(`tests/interop/serde_missing_conformance.tswift`):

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
  --> account.tswift:7:1
   |
 7 | / @derive(Serialize)
 8 | | struct Account {
 9 | |     var name: String
10 | |     var secret: Secret
   | |     ------------------ required by this call
11 | | }
   | |_^ unsatisfied protocol requirement
```

Not there yet: attribute arguments for a derive's helper attributes (serde's
`#[serde(rename = "…")]` has no tswift spelling, because `@name(…)` only takes identifiers),
attribute macros (`@tokio.main`), and calling a crate's functions by path (`serde_json.to_string(…)`
in an expression); import the function instead.

## Using tswift code from Rust

`tswiftc` accepts rustc's flags, so it can build a library:

```console
$ tswiftc mylib.tswift --crate-type lib --crate-name mylib -o libmylib.rlib
```

A Rust crate can then link it with `--extern mylib=libmylib.rlib` (plus `-L` for the directory of
`libtswift_rt.rlib`) and call its items. Function names include the argument labels, so
`public func greet(person name: String)` is `mylib::greet__person` in Rust. This mangling is an
implementation detail, not a stable interface yet. Only `public` declarations, and the `public`
members of public types, are visible outside the crate (see
[access control](modules.md#access-control)); another tswift module imports the library with
`import mylib` (see [Libraries](modules.md#libraries)).

## What is not there yet

- A package registry: crates come from a Cargo package passed with `--deps` (or named in a
  package's `tswift.toml`).
- Expression paths into Rust modules (`std.mem.swap`), Rust macros (`vec!`, `format!`), lifetimes,
  `unsafe`, and raw pointers.
- Attribute macros, and arguments for a derive's helper attributes
  ([issue #9](https://github.com/satishbabariya/rustyswift/issues/9)).

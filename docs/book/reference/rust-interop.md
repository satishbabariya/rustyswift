# Rust interop

tswift compiles to the same rustc AST that Rust source would produce, so tswift code and Rust code
meet at the level of types and traits, not through a foreign-function interface. This chapter is
about what works **today**. Using third-party crates, multi-file modules and a stable library ABI
are planned ([issue #10](https://github.com/satishbabariya/rustyswift/issues/10)).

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

Derives from procedural-macro crates (such as serde's `Serialize`) do not work yet
([issue #9](https://github.com/satishbabariya/rustyswift/issues/9)).

## Using tswift code from Rust

`tswiftc` accepts rustc's flags, so it can build a library:

```console
$ tswiftc mylib.tswift --crate-type lib --crate-name mylib -o libmylib.rlib
```

A Rust crate can then link it with `--extern mylib=libmylib.rlib` (plus `-L` for the directory of
`libtswift_rt.rlib`) and call its items. Function names include the argument labels, so
`public func greet(person name: String)` is `mylib::greet__person` in Rust. This mangling is an
implementation detail, not a stable interface yet.

## What is not there yet

- Third-party crates: there is no `import` of a crate and no Cargo integration
  ([issue #10](https://github.com/satishbabariya/rustyswift/issues/10)).
- Multi-file programs: one `.tswift` file is one crate.
- Expression paths into Rust modules (`std.mem.swap`), Rust macros (`vec!`, `format!`), lifetimes,
  `unsafe`, and raw pointers.
- Procedural-macro derives and attribute macros
  ([issue #9](https://github.com/satishbabariya/rustyswift/issues/9)).

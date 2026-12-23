# Modules, access control and packages

A RustySwift **module** is a set of `.swift` files compiled together into one Rust crate, the way a
Swift module is a set of `.swift` files. Every top-level declaration of every file is visible in
all the other files, with no `import` and in any order. A module is either a program or a
**library** that other modules `import`. A **package** is a directory with a `rustyswift.toml`
manifest that names a module (or [several](#several-modules-in-one-package)) and its dependencies, and is built by `rustyswift build`, `run` and `test`.

## Compiling several files

Give `rustyswiftc` (or `rustyswift build`) several files, or a directory, which stands for every `.swift`
file under it:

```console
$ rustyswiftc main.swift shapes.swift report.swift -o report
$ rustyswiftc Sources/ -o report
$ rustyswift build Sources/ -o report
$ rustyswift run Sources/
```

All the files are parsed, indexed and lowered together, so a struct in one file can be extended in
a second and made to conform to a protocol from a third. Diagnostics point at the file and line
the problem is in.

Top-level code (statements outside any declaration) is allowed only in a file named
`main.swift`, or in the only file of a one-file program, as in Swift. Top-level `let`s and
`var`s are allowed in every file, and are globals visible in every file of the module. One in
`main.swift` is initialized when its declaration runs; one in another file (or in a library) the
first time it is used, as in Swift.

```swift
// file: main.swift
let c = Circle(radius: 2)
print(c.describe(), c.diameter)
print(unitCircle.area(), Units.name)

// file: circle.swift
struct Circle: Shape {
    var radius: Int
    func area() -> Int { 3 * radius * radius }
}

let unitCircle = Circle(radius: 1)

// file: shape.swift
protocol Shape {
    func area() -> Int
}

extension Shape {
    func describe() -> String { "a shape of area \(area())" }
}

// An extension of a type from another file.
extension Circle {
    var diameter: Int { radius * 2 }
}

enum Units {
    static let name = "cm²"
}
```

```output
a shape of area 12 4
3 cm²
```

Code outside `main.swift` must be in a declaration:

```swift,fail
// file: main.swift
print(greeting)

// file: setup.swift
let greeting = "hello"
print("setting up")
```

```error
expressions are not allowed at the top level
setup.swift:3:1
top-level code is only allowed in `main.swift`
```

## Access control

RustySwift has Swift's four access levels, and each one is a Rust visibility:

| RustySwift | visible in | Rust |
|---|---|---|
| `open` | like `public`; other modules can also subclass the class and override the member | `pub` |
| `public` | every module that imports this one | `pub` |
| `internal` (the default) | every file of this module | `pub(crate)` |
| `fileprivate` | this file | private to the file's Rust module |
| `private` | the enclosing declaration and its extensions in this file (a top-level `private` declaration: this file) | private to the file's Rust module, and checked by the compiler |

In a module of several files, each file is lowered to its own (private) Rust module, and each one
imports the names the other files declare without `private` or `fileprivate`. Two files may
therefore each have a `private` constant, global variable, function or type with the same name,
and each file uses its own; two internal declarations with the same name are an "invalid
redeclaration".

A `private` member is Swift's (SE-0169): it is visible in the declaration of its type, in the
types nested in it, and in the extensions of the type in the same file, and nowhere else, even in
the same file. A superclass's private members are not visible in a subclass, nor a protocol
extension's in a conforming type. A struct with a private stored property has a private
memberwise initializer (the one without arguments, when every property has a default, is not).
`fileprivate` makes a member visible in the whole file.
`private(set)` is accepted and does not restrict the setter.

```swift,fail
struct Counter {
    private var count = 0
    struct Report {
        func text(_ c: Counter) -> String { "count \(c.count)" }  // a nested type: visible
    }
}

extension Counter {
    mutating func bump() { count += 1 }  // an extension in the same file: visible
}

func peek(_ c: Counter) -> Int {
    c.count
}
```

```error
'count' is inaccessible due to 'private' protection level
a `private` member is visible only in the declaration of `Counter` and its extensions in the same file; use `fileprivate` for the whole file
```

Across files, a declaration that is `private` or `fileprivate` is not visible at all:

```swift,fail
// file: main.swift
let v = Vault()
print(v.code)

// file: vault.swift
struct Vault {
    fileprivate var code = 1234
}
```

```error
'code' is inaccessible due to 'fileprivate' protection level
a `fileprivate` member of `Vault` is visible only in the file that declares it
```

```swift,fail
// file: main.swift
print(secret())

// file: vault.swift
fileprivate func secret() -> Int { 42 }
```

```error
cannot find function `secret` in this scope
`secret` exists but is inaccessible due to its protection level
```

The members of a `public` type are `internal` unless they are marked `public` too, so a library
chooses exactly what its clients see. As in Swift, the memberwise initializer of a struct is
`internal`: a public struct that clients construct needs a `public init`.

```swift
public struct Point {
    public var x: Int
    public var y: Int
    var cache: Int   // internal: not visible to the library's clients

    public init(x: Int, y: Int) {
        self.x = x
        self.y = y
        self.cache = x + y
    }

    public func sum() -> Int { cache }
}

print(Point(x: 1, y: 2).sum())
```

```output
3
```

## Libraries

A module compiled with `--crate-type lib` is a library: an `.rlib`, plus an **interface** file next
to it with the extension `.rustyswiftmodule`. The interface holds the library's `public` declarations
(and the extensions of its public types), as RustySwift source. Top-level code is not allowed in a
library.

```console
$ rustyswiftc Geometry/ --crate-type lib --crate-name Geometry -o build/libGeometry.rlib
$ ls build
libGeometry.rlib  libGeometry.rustyswiftmodule
```

Another module imports it by name, and gets the crate with `--extern` (the doc tests skip this
sample, which needs the library built first; `tests/modules/run.sh` builds and runs the same code):

```swift,ignore
import Geometry

let p = Point(x: 3, y: 4)
print(p.distance(to: origin()))
```

```console
$ rustyswiftc main.swift --extern Geometry=build/libGeometry.rlib -o app
```

`import Geometry` brings every public name of the library into the importing file (Swift's
`import` is per file too) and reads its interface, so calls get their argument labels, stored
properties are fields, and `try` knows which functions throw. The library's internal declarations
are not visible. A name can be qualified by its module, as in Swift: `Geometry.origin()`,
`Geometry.Point`, and `Swift.min(a, b)` for the standard library. Inside a type with a `min`
member, `Swift.min` reaches the global function.

A library's public nested types are named as in the library: `Canvas.Pixel`, or
`Graphics.Canvas.Pixel` with the module, and `Box<Int>.Slot` for one inside a generic type. A
nested type without `public` is internal to the library, and naming it from a client is
"'Cache' is inaccessible due to 'internal' protection level".

A library's `public` global variables and constants, and the `public static var`s of its public
types, are shared with its clients: a client reads and writes the library's own variable, with
the same run-time checks. The interface lists each global with its type (`public var unitCount:
Int`). A stored property written without a type (`public static var table =
defaults()`) gets the type the library inferred, so clients can use it even when its initializer
calls internal code. The `static var`s of a public type's extensions are shared the same way. Its initializer stays in the library, which runs it the first time the variable is used.

The internal declarations of a library are not visible to a client:

```text
error[E0616]: property `label` of `Geometry.Point` is inaccessible due to its protection level
 --> BadApp/src/main.swift:7:9
  |
7 | print(p.label)
  |         ^^^^^ inaccessible property
```

`tests/modules/` builds this library and two programs that use it; packages (next section) do the
`--extern` bookkeeping.

### Subclassing across modules

A client subclasses a library's `open class` and overrides its `open` members, as in Swift
(`tests/modules/packages/Zoo` and `ZooApp`):

```swift,ignore
// the library Zoo
open class Animal {
    public let name: String
    public init(name: String) { self.name = name }
    open func speak() -> String { "..." }
    public func intro() -> String { "\(name) says \(speak())" }
}

// a client
import Zoo

class Cat: Animal {
    override func speak() -> String { "meow" }
}

let pets: [Animal] = [Animal(name: "generic"), Cat(name: "tom")]
for p in borrow pets {
    print(p.intro())   // generic says ..., then tom says meow
}
```

- `Cat` inherits `init(name:)` by Swift's rules, calls the library's initializer for the
  library's part of the object, and overrides the slot of the library's dispatch trait.
- A `public` class that is not `open`, and a member of an `open class` that is not `open`,
  cannot be subclassed or overridden outside the library: "cannot inherit from non-open class
  'Dog' outside of its defining module", "overriding non-open instance method outside of its
  defining module".
- A client can override a library's `open` `async` method, and the library's own calls reach
  the override (`tests/modules/packages/CopiersApp`). It can override an `open` generic method
  too when each of the method's type parameters is constrained by one protocol,
  `CustomStringConvertible` or one of the library's whose `any P` exists, and is only the type of
  parameters passed by value (`func tag<L: Labeled>(_ l: L, times: Int) -> String`). Other generic
  methods cannot be overridden from another module yet: the library dispatches those among the
  classes it was compiled with, and the error says which part of the signature is the problem.
- The client compiles the library's classes from its interface with the same rules the library
  used (inherited initializers, subscripts and overridable properties), so both agree on the Rust
  names. Changing a class from `public` to `open` changes its Rust type, like any interface
  change: rebuild the clients.

## Packages

A package is a directory with a `rustyswift.toml` manifest, its module's files in `src/`, and test
programs in `tests/`:

```text
App/
├── rustyswift.toml
├── src/
│   ├── main.swift
│   └── report.swift
└── tests/
    └── report_test.swift   (+ report_test.out, the expected output)
```

```toml
[package]
name = "App"            # the module name; `import App` for a library
type = "bin"            # "bin" (a program, the default) or "lib" (a library)
# path = "Sources/App"  # where its files are (default: src/)

[dependencies]
Geometry = { path = "../Geometry" }   # another rustyswift package; it must be a library
Json = { git = "https://github.com/acme/json.git", tag = "v1.2.0" }   # or branch = "…", rev = "…"

[rust]
deps = "rust-deps"      # a Cargo package whose [dependencies] the module can import

[async]
threads = 4             # run tasks on 4 worker threads (or "auto": one per CPU)
```

`[rust] deps` is the `--deps` flag of [Rust interop](rust-interop.md#using-rust-crates): the
Cargo package's crates are built with RustySwift's toolchain and can be imported (`import serde`).

`[async] threads` is the `--threads` flag of [Concurrency](concurrency.md#running-tasks-on-several-threads):
the program's tasks run on the threaded executor. It is the root package's setting: every module
of the build, its dependencies included, is compiled for that executor, since they link one
runtime. `rustyswift build|run|test --threads N` overrides it. Without it, tasks run on the
default single-threaded executor.

The manifest is a small subset of TOML: sections, strings, numbers and one-line inline tables.

In a package directory (or below one):

| command | what it does |
|---|---|
| `rustyswift build` | build the dependencies, then the package, into `.build/debug/` (`--release`: `.build/release/`) |
| `rustyswift run [args…]` | build, then run the program with `args` |
| `rustyswift test` | build, then compile and run every program in `tests/`; a library package can be `import`ed by them |

A program builds to `.build/debug/<name>`; a library to `.build/debug/lib<name>.rlib` and its
interface. Dependencies are built first, into the same directory, and only rebuilt when their
files change.

Dependencies that do not depend on each other compile in parallel, up to one per CPU core
(`RUSTYSWIFT_JOBS=<n>` sets the number). A debug build is incremental, as with Cargo: rustc keeps
its work in `.build/debug/incremental/`, so a rebuild after a small change reuses most of the
previous one, and splits each module into 32 codegen units (rather than rustc's 256 for an
incremental build), which makes a clean build of a large module faster at no cost to a rebuild.
A `--release` build is not incremental and keeps rustc's defaults.

### Several modules in one package

A large program is easier to build as several modules: each compiles on its own, independent
ones in parallel, and a change to one rebuilds only it and the modules that import it. A
package's `[targets]` are library modules with their own source directories, built by the same
`rustyswift build`:

```toml
[package]
name = "Layers"
path = "Sources/Layers"   # the package's own module (default: src/)

[dependencies]
Geometry = { path = "../Geometry" }

[targets]
Model = { path = "Sources/Model" }                  # path defaults to the target's name
Store = { path = "Sources/Store", deps = "Model" }  # targets it imports (separated by spaces or commas)
```

Every target can import the package's `[dependencies]` and the targets its `deps` names; the
package's own module, and its `tests/`, can import all of them. Targets are libraries (their
`public` declarations are their interface), their names must differ from the package's and its
dependencies', their directories must be inside the package directory and must not overlap, and they may not depend on each other in a
cycle. `tests/modules/packages/Layers` is an example.

### Git dependencies and `rustyswift.lock`

A dependency can come from a git repository: `{ git = "<url>", version = "^1.2" }` (the newest
tag, `v1.4.0` or `1.4.0`, that the requirement allows), `tag = "v1.2.0"`, `branch = "main"`,
`rev = "<commit>"`, or none of them for the repository's default branch. Version requirements are
Cargo's: `^1.2` (also written `1.2`: at least 1.2.0, below 2.0.0), `~1.2.3` (below 1.3.0),
`=1.2.3`, `>=1.2, <3`, `*`; a pre-release tag (`v2.0.0-beta.1`) is chosen only by a requirement
that names a pre-release. A local repository works
too (`git = "../json"`). The first build resolves each git dependency, its dependencies' too, to a
commit and records it in `rustyswift.lock` next to the root package's manifest:

```toml
[git]
Json = { git = "https://github.com/acme/json.git", ref = "tag=v1.2.0", rev = "4f1c2a…" }
```

Later builds use the recorded commits, even when a branch has moved on, so commit the lock file
and every build of a revision builds the same code. `rustyswift update` resolves every git
dependency again and rewrites the lock file; changing a dependency's `git`, `tag`, `branch` or `rev`
in a manifest resolves that one again on the next build. `rustyswift build --locked` (and `run`,
`test`) fails instead of changing the lock file, for CI. Commits are checked out once into the
cache (`~/.cache/rustyswift/git`), shared by every package, so a build whose commits are already
there needs no network.

Two libraries may declare the same name. A name used without its module must then be qualified,
as in Swift: `Metric.convert(2)`, `Imperial.Length(value: 4)`, `Metric.unitName` each reach their own
library's declaration (`tests/modules/packages/UnitsApp`).

## What is not there yet

- Public extensions of types from other crates (`extension Int { public func … }`) are not
  exported, and a class's stored properties are exported with the class.
- The interface is the source of the public declarations, bodies included. There is no binary
  module format, no versioning, and no resilience: rebuild the clients when a library changes.
- Packages come from local paths and git repositories; there is no registry. One version of each
  package is used in a build: when two packages require one by version (`^1.0` and `~1.0.0`), it
  is the newest version both allow, and requirements that no version meets are an error.

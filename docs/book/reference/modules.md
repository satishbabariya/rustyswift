# Modules, access control and packages

A tswift **module** is a set of `.tswift` files compiled together into one Rust crate, the way a
Swift module is a set of `.swift` files. Every top-level declaration of every file is visible in
all the other files, with no `import` and in any order. A module is either a program or a
**library** that other modules `import`. A **package** is a directory with a `tswift.toml`
manifest that names a module and its dependencies, and is built by `tswift build`, `run` and `test`.

## Compiling several files

Give `tswiftc` (or `tswift build`) several files, or a directory, which stands for every `.tswift`
file under it:

```console
$ tswiftc main.tswift shapes.tswift report.tswift -o report
$ tswiftc Sources/ -o report
$ tswift build Sources/ -o report
$ tswift run Sources/
```

All the files are parsed, indexed and lowered together, so a struct in one file can be extended in
a second and made to conform to a protocol from a third. Diagnostics point at the file and line
the problem is in.

Top-level code (statements outside any declaration) is allowed only in a file named
`main.tswift`, or in the only file of a one-file program, as in Swift. Top-level `let`s and
`var`s are allowed in every file, and are globals visible in every file of the module. One in
`main.tswift` is initialized when its declaration runs; one in another file (or in a library) the
first time it is used, as in Swift.

```swift
// file: main.tswift
let c = Circle(radius: 2)
print(c.describe(), c.diameter)
print(unitCircle.area(), Units.name)

// file: circle.tswift
struct Circle: Shape {
    var radius: Int
    func area() -> Int { 3 * radius * radius }
}

let unitCircle = Circle(radius: 1)

// file: shape.tswift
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

Code outside `main.tswift` must be in a declaration:

```swift,fail
// file: main.tswift
print(greeting)

// file: setup.tswift
let greeting = "hello"
print("setting up")
```

```error
expressions are not allowed at the top level
setup.tswift:3:1
top-level code is only allowed in `main.tswift`
```

## Access control

tswift has Swift's four access levels, and each one is a Rust visibility:

| tswift | visible in | Rust |
|---|---|---|
| `open` | like `public`; other modules can also subclass the class and override the member | `pub` |
| `public` | every module that imports this one | `pub` |
| `internal` (the default) | every file of this module | `pub(crate)` |
| `fileprivate` | this file | private to the file's Rust module |
| `private` | this file | private to the file's Rust module |

In a module of several files, each file is lowered to its own (private) Rust module, and each one
imports the names the other files declare without `private` or `fileprivate`. Two files may
therefore each have a `private` constant, global variable, function or type with the same name,
and each file uses its own; two internal declarations with the same name are an "invalid
redeclaration". A one-file program is a single Rust module, so `private` has no
effect there.

As in Swift, `private` on a member is file-wide, not limited to the type's declaration (Swift's
`private` also admits extensions in the same file), and `private(set)` is accepted and ignored.

```swift,fail
// file: main.tswift
let v = Vault()
print(v.code)
print(secret())

// file: vault.tswift
struct Vault {
    private var code = 1234
}

fileprivate func secret() -> Int { 42 }
```

```error
property `code` of `Vault` is inaccessible due to its protection level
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
to it with the extension `.tswiftmodule`. The interface holds the library's `public` declarations
(and the extensions of its public types), as tswift source. Top-level code is not allowed in a
library.

```console
$ tswiftc Geometry/ --crate-type lib --crate-name Geometry -o build/libGeometry.rlib
$ ls build
libGeometry.rlib  libGeometry.tswiftmodule
```

Another module imports it by name, and gets the crate with `--extern` (the doc tests skip this
sample, which needs the library built first; `tests/modules/run.sh` builds and runs the same code):

```swift,ignore
import Geometry

let p = Point(x: 3, y: 4)
print(p.distance(to: origin()))
```

```console
$ tswiftc main.tswift --extern Geometry=build/libGeometry.rlib -o app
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
 --> BadApp/src/main.tswift:7:9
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
- The client compiles the library's classes from its interface with the same rules the library
  used (inherited initializers, subscripts and overridable properties), so both agree on the Rust
  names. Changing a class from `public` to `open` changes its Rust type, like any interface
  change: rebuild the clients.

## Packages

A package is a directory with a `tswift.toml` manifest, its module's files in `src/`, and test
programs in `tests/`:

```text
App/
├── tswift.toml
├── src/
│   ├── main.tswift
│   └── report.tswift
└── tests/
    └── report_test.tswift   (+ report_test.out, the expected output)
```

```toml
[package]
name = "App"            # the module name; `import App` for a library
type = "bin"            # "bin" (a program, the default) or "lib" (a library)

[dependencies]
Geometry = { path = "../Geometry" }   # another tswift package; it must be a library

[rust]
deps = "rust-deps"      # a Cargo package whose [dependencies] the module can import
```

`[rust] deps` is the `--deps` flag of [Rust interop](rust-interop.md#using-rust-crates): the
Cargo package's crates are built with tswift's toolchain and can be imported (`import serde`).
The manifest is a small subset of TOML: sections, strings and one-line inline tables.

In a package directory (or below one):

| command | what it does |
|---|---|
| `tswift build` | build the dependencies, then the package, into `.build/debug/` (`--release`: `.build/release/`) |
| `tswift run [args…]` | build, then run the program with `args` |
| `tswift test` | build, then compile and run every program in `tests/`; a library package can be `import`ed by them |

A program builds to `.build/debug/<name>`; a library to `.build/debug/lib<name>.rlib` and its
interface. Dependencies are built first, into the same directory, and only rebuilt when their
files change.

## What is not there yet

- A `private` member declared in an extension in another file than its type is lowered into the
  type's `impl`, so it is visible in both files (looser than Swift).
- Public extensions of types from other crates (`extension Int { public func … }`) are not
  exported, and a class's stored properties are exported with the class.
- The interface is the source of the public declarations, bodies included. There is no binary
  module format, no versioning, and no resilience: rebuild the clients when a library changes.
- Packages come from local paths only; there is no registry or version resolution.

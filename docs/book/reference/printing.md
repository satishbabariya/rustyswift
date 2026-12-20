# Printing

## `print`

`print(items…, separator: " ", terminator: "\n")` writes its arguments to standard output,
separated by `separator` and followed by `terminator`, as in Swift.

```swift
print("a", 1, 2.5, true)
print("a", "b", "c", separator: "-")
print("no newline", terminator: "")
print("!")
print()
print("done")
```

```output
a 1 2.5 true
a-b-c
no newline!

done
```

## How values are formatted

`print` and string interpolation (`"\(x)"`) format values the way Swift does:

| value | prints |
|---|---|
| `Int`, `Bool` | `42`, `true` |
| `Double`, `Float` | always with a fraction or an exponent: `1.0`, `0.1`, `1e+16` |
| `String`, `Character` | the text itself |
| an `Optional` | `Optional(42)`, `nil` |
| an array | `[1, 2]`, with strings quoted: `["a", "b"]` |
| a dictionary | `["k": 1]` (in unspecified order) |
| a tuple | `(1, "one")` |
| a range | `0..<3`, `1...5`; `PartialRangeFrom<Int>(lowerBound: 2)` for `2...` |
| a `Result` | `success(3)`, `failure(main.E.bad)` |

Inside a container, strings and characters are quoted, as Swift's `debugDescription` does.

```swift
let name: String? = "Ada"
let missing: Int? = nil
let c: Character = "x"
print(42, 1.0, 0.1, "text", c)
print(name, missing, [1, 2], ["a", "b"], [c])
print(["k": 1], (1, "one"), [[1.5], [2]])
print("interpolated: \(name) \([1, 2]) \(3.0)")
```

```output
42 1.0 0.1 text x
Optional("Ada") nil [1, 2] ["a", "b"] ["x"]
["k": 1] (1, "one") [[1.5], [2.0]]
interpolated: Optional("Ada") [1, 2] 3.0
```

`debugPrint` takes the same arguments as `print` and prints each value's `debugDescription`:
strings and characters are quoted, and a range or `Result` inside a container is shown with its
type, as in Swift.

```swift
enum E: Error { case bad }
let r: Result<Int, E> = .failure(.bad)
debugPrint("tab\t", 1...3, Optional(2))
print(0..<3, [0..<3], r)
```

```output
"tab\t" ClosedRange(1...3) Optional(2)
0..<3 [Range(0..<3)] failure(main.E.bad)
```

Rust std's error types print their message (`Display`), and inside a `Result` or a container
their Rust `Debug` form, the way Swift shows an error's `debugDescription`:

```swift
let ok: Result<Int, std.num.ParseIntError> = "7".parse()
let bad: Result<Int, std.num.ParseIntError> = "x".parse()
print(ok, bad)
if case .failure(let e) = bad {
    print(e)
}
```

```output
success(7) failure(ParseIntError { kind: InvalidDigit })
invalid digit found in string
```

This covers `std.io.Error` and `std.io.ErrorKind`, the parse errors of `std.num`, `std.str` and
`std.char`, `std.string.FromUtf8Error`, `std.fmt.Error`, `std.env.VarError`,
`std.net.AddrParseError`, `std.time.SystemTimeError`, the `std.sync.mpsc` receive errors and
`std.ffi.NulError`.

## Rust types

A Rust type has no Swift `description`, so RustySwift picks the closest Rust trait, the way Swift
prefers `CustomStringConvertible` to reflection:

- `print`, interpolation and `String(describing:)` use the type's `Display` when it has one, and
  its `Debug` form otherwise.
- `debugPrint`, and an element, payload or stored property, use its `Debug` form, Rust's
  counterpart of `debugDescription`.

Rust std's common value types follow these rules inside Swift containers and your structs too. A
path prints its text, and inside a container it is quoted like a `String`. Rust's collections
print like Swift's: `VecDeque`, `LinkedList` and `BTreeSet` like an array, `BTreeMap` like a
dictionary.

```swift
import std.time
import std.net

let path = std.path.PathBuf.from("/tmp/notes.txt")
let wait = Duration.from_millis(1500)
let ip: IpAddr = "127.0.0.1".parse().unwrap()
print(path, wait, ip)
print("saving \(path) in \(wait)")
print([path], Optional(ip), [wait])
debugPrint(path)

var ranks = std.collections.BTreeMap<String, Int>()
ranks.insert("b", 2)
ranks.insert("a", 1)
print(ranks)

struct Server {
    var root: std.path.PathBuf
    var timeout: Duration
}
print(Server(root: path.clone(), timeout: wait))
```

```output
/tmp/notes.txt 1.5s 127.0.0.1
saving /tmp/notes.txt in 1.5s
["/tmp/notes.txt"] Optional(127.0.0.1) [1.5s]
"/tmp/notes.txt"
["a": 1, "b": 2]
Server(root: "/tmp/notes.txt", timeout: 1.5s)
```

The std types covered: `std.path.PathBuf` and `Path`, `std.ffi.OsString`, `OsStr`, `CString` and
`CStr`, `std.time.Duration`, `Instant` and `SystemTime`, the `std.net` addresses, `std.thread.ThreadId`,
`std.cmp.Ordering`, the collections of `std.collections`, and the error types above.

A crate's type follows the same rules: `print(json)` shows a `serde_json.Value` as JSON (its
`Display`), and `debugPrint(json)` shows its `Debug` form. An `Optional`, a `Result`, a
dictionary or a set of crate values prints in Swift's format, with each value's `Debug` form:
`Optional(Null)`, `failure(Error("EOF while parsing", …))`, `["k": Number(1)]`. Deeper inside, for
example an array of optional crate values, the whole value prints with Rust's `Debug`
(`[Some(Null)]`): choosing the format per element would need a Rust feature (specialization)
that RustySwift does not rely on. A struct of yours with a stored property of a crate type prints
with Rust's `Debug` (`Config { value: Null }`).

## Your own types: `CustomStringConvertible`

A type that conforms to `CustomStringConvertible` prints its `description`, in `print`, in
interpolation, and with `String(describing:)`:

```swift
struct Money: CustomStringConvertible {
    var cents: Int
    var description: String {
        let c = cents % 100
        return "$\(cents / 100).\(c < 10 ? "0" : "")\(c)"
    }
}

let price = Money(cents: 1205)
print(price)
print("total: \(price)")
print(String(describing: price))
```

```output
$12.05
total: $12.05
$12.05
```

`CustomStringConvertible` becomes Rust's `Display` trait, so a conforming type can also be used
wherever Rust expects `Display`.

## Your own types without a `description`

A struct or enum without a `description` prints the way Swift prints it by reflection: the type
name and its stored properties, or the case and its payload. Inside a container (an array, an
optional, a dictionary, a struct field) the type name is qualified with the module name, `main`,
exactly as Swift does for a script.

```swift
struct Point {
    var x: Int
    var y: Int
}
struct Wrapper<T> {
    var value: T
}
enum Shape {
    case circle(radius: Double)
    case dot
}

let p: Point? = Point(x: 1, y: 1)
print(Point(x: 1, y: 2))
print(Shape.circle(radius: 2.0), Shape.dot)
print([Point(x: 1, y: 2)], p)
print(Wrapper(value: "hi"))
```

```output
Point(x: 1, y: 2)
circle(radius: 2.0) dot
[main.Point(x: 1, y: 2)] Optional(main.Point(x: 1, y: 1))
Wrapper<String>(value: "hi")
```

A type with a `description` uses it everywhere, in containers too:

```swift
struct Money: CustomStringConvertible {
    var cents: Int
    var description: String { "$\(cents / 100)" }
}
print([Money(cents: 500), Money(cents: 1200)], Optional(Money(cents: 100)))
```

```output
[$5, $12] Optional($1)
```

A type whose stored properties cannot be printed (an `any P` or a closure) falls back to Rust's
`Debug` format, or cannot be printed at all.

Error enums print their case, as Swift does:

```swift
enum ParseError: Error {
    case empty
    case invalid(String)
}
print(ParseError.empty, ParseError.invalid("x"))
```

```output
empty invalid("x")
```

## Printing generic values

A generic function can print a value of its type parameter, or of an associated type of one, as
Swift does. RustySwift adds the bound Rust needs (`T: SwiftDescription`) to the function, and to any
generic function that passes its own parameter on to it:

```swift
func show<T>(_ x: T) {
    print("value: \(x)")
}
func twice<T>(_ x: T) {
    show(copy x)
    show(x)
}
show(1)
twice("one")
```

```output
value: 1
value: one
value: one
```

A method of a generic type can print a value of the type's own parameter too. The method, and
the type's methods that call it, get the same implied bound:

```swift
struct Box<T> {
    var value: T
    func show() { print("value: \(value)") }
    func twice() { show(); show() }
}
Box(value: 1).twice()
```

```output
value: 1
value: 1
```

Implementations of protocol requirements are the exception: there the bound cannot be added. That
includes `description` itself. Such a method of a generic type needs a `CustomStringConvertible`
constraint on `T`:

```swift,fail
protocol Shows { func show() }
struct Box<T>: Shows {
    var value: T
    func show() { print("\(value)") }
}
Box(value: 1).show()
```

```error
cannot print or interpolate a value of type `T`
`T: CustomStringConvertible`
```

```swift
struct Box<T: CustomStringConvertible> {
    var value: T
    func show() { print("value: \(value)") }
}
Box(value: 1).show()
Box(value: "one").show()
```

```output
value: 1
value: one
```

## Not supported yet

- `dump`.
- `print(…, to: &stream)`.

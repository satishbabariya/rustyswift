# Errors

RustySwift has Swift's error-handling syntax (`throws`, `throw`, `try`, `do`/`catch`) on top of Rust's
error model: a throwing function returns a `Result`, and `try` is Rust's `?`. Errors are ordinary
return values. There is no unwinding, and the cost of a `throw` is the cost of a `return`.

## Declaring errors

Any struct or enum that conforms to `Error` can be thrown. A conformance can also come through a
protocol that refines `Error`. Conforming derives `Debug`, `Display` and `std::error::Error` for
the type.

```swift
enum ParseError: Error {
    case empty
    case invalid(String)
}

struct Timeout: Error {}

protocol HTTPError: Error {
    var status: Int { get }
}
struct NotFound: HTTPError {
    var status: Int { 404 }
}

do {
    throw NotFound()
} catch let e as NotFound {
    print(e.status)
} catch {}
```

```output
404
```

A class that conforms to `Error` can be thrown too, with or without subclasses. A
`catch let e as C`, `catch is C` or `error as? C` matches a thrown object of `C` or of a subclass,
as in Swift, and `print(error)` prints its description:

```swift
class Failure: Error {
    let code: Int
    init(code: Int) { self.code = code }
}
final class Timeout: Failure {}

func fetch(_ n: Int) throws -> Int {
    if n < 0 { throw Timeout(code: n) }
    return n
}

do {
    _ = try fetch(-3)
} catch let f as Failure {
    print("failure", f.code, f is Timeout)
} catch {}
```

```output
failure -3 true
```

A generic error type is an error for every type argument that can be printed (every type that
conforms to `Debug`, which every RustySwift value type and class does). With typed throws, a `catch`
clause names its cases without the type arguments:

```swift
enum GraphError<Node>: Error {
    case missing(Node)
    case cycle([Node])
}

func find(_ n: Int) throws(GraphError<Int>) -> Int {
    if n < 0 { throw GraphError.cycle([n, -n]) }
    throw GraphError.missing(n)
}

do {
    _ = try find(7)
} catch GraphError.missing(let n) {
    print("missing", n)
} catch GraphError.cycle(let path) {
    print("cycle", path)
}
```

```output
missing 7
```

## Throwing functions

There are two kinds of throwing function:

| declaration | Rust return type | what can be thrown |
|---|---|---|
| `func f() throws(E) -> T` (typed throws) | `Result<T, E>` | only `E` |
| `func f() throws -> T` (untyped) | `Result<T, Box<dyn Error>>` | any `Error` |

`throw e` returns the error. Inside a throwing function, `return v` returns `Ok(v)`.

```swift
enum ParseError: Error {
    case empty
    case invalid(String)
}

func parseDigit(_ s: String) throws(ParseError) -> Int {
    if s.isEmpty { throw .empty }
    guard let n = Int(s) else { throw ParseError.invalid(s) }
    return n
}

func sumDigits(_ a: String, _ b: String) throws(ParseError) -> Int {
    let x = try parseDigit(a)
    let y = try parseDigit(b)
    return x + y
}

do {
    print(try sumDigits("4", "5"))
    print(try sumDigits("4", "x"))
} catch .invalid(let s) {
    print("invalid input: \(s)")
} catch .empty {
    print("empty input")
}
```

```output
9
invalid input: x
```

With typed throws, `throw .empty` can use the implicit member syntax, and `catch` clauses can
match the error's cases directly.

## `try`

`try expr` propagates the error of every throwing call in `expr` to the caller (or to the
enclosing `do`). A call to a throwing function without `try` is a type error, and the compiler
says so:

```swift,fail
enum E: Error { case bad }
func f() throws(E) -> Int { 1 }

func g() -> Int {
    let x: Int = f()
    return x
}
```

```error
calls to a `throws` function must be marked with `try`
```

`try` needs somewhere to send the error: a throwing function, or a `do` with a catch-all. In
top-level code, an error that nothing catches stops the program, as in Swift:

```swift,trap
enum E: Error { case bad }
func f(_ x: Int) throws(E) -> Int {
    if x < 0 { throw .bad }
    return x
}
print(try f(1))
print(try f(-1))
```

```output
1
```

```trap
Fatal error: Error raised at top level: bad
```

A `try` on an expression that calls no throwing function is only a warning, as in Swift ("no
calls to throwing functions occur within 'try' expression"), and the value is used as it is.
`try?` of it is an optional, and `try!` of it is the value:

```swift
func double(_ x: Int) -> Int { x * 2 }
let a = try double(2)
print(a, try? double(3) as Any, try! double(4))
```

```output
4 Optional(6) 8
```

Inside a function that does not throw, a `try` outside `do`/`catch` is an error:

```swift,fail
enum E: Error { case bad }
func f() throws(E) -> Int { 1 }
func g() -> Int {
    try f()
}
```

```error
errors thrown here are not handled
mark the enclosing function `throws`, or wrap the call in `do { … } catch { … }`
```

So is a `do` whose clauses may not catch every error, in a function that does not throw (at top
level, an error no clause catches stops the program):

```swift,fail
enum E: Error { case a, b }
func f() throws { throw E.a }
func g() {
    do {
        try f()
    } catch E.a {
        print("a")
    }
}
```

```error
errors thrown from here are not handled because the enclosing catch is not exhaustive
```

`try` covers everything to its right, so `try! a() == b` and `try? a() + b()` apply to both calls:

```swift
enum E: Error { case bad }
func f(_ x: Int) throws(E) -> Int {
    if x < 0 { throw .bad }
    return x
}
print(try! f(2) == 2, try? f(1) + f(-1))
```

```output
true nil
```

This holds for methods called through implicit `self` as well, and for conditions:

```swift
enum E: Error { case bad }
struct Calc {
    func eval(_ x: Int) throws -> Int {
        if x < 0 { throw E.bad }
        return x
    }
    func run() throws -> Int {
        var n = 0
        while try eval(n) < 2 { n += 1 }
        return try -eval(3) + n
    }
}
print(try Calc().run())
```

```output
-1
```

A Rust function does not say that it throws, so for Rust code the compiler places `try` by
position. In a method chain that starts with a call of a Rust function by path
(`std.fs.metadata(p)`, `fs.read_to_string(p)` after `import std.fs`, `File.open(p)` for an
imported Rust type), `try` applies to that call, the one that returns a `Result`, and the methods
after it are called on its value:

```swift
import std.fs

func size(_ path: String) throws -> UInt64 {
    try std.fs.metadata(path).len()
}
print((try? size("/no/such")) == nil, try! fs.metadata("/").is_dir())
```

```output
true true
```

A Rust method later in the chain that also returns a `Result` takes its own `try`:
`try (try fs.File.open(p)).metadata()`.

## `try?` and `try!`

`try? expr` turns an error into `nil` (Rust's `.ok()`); the result is an optional. `try! expr`
traps on an error (`.unwrap()`).

```swift
struct Oops: Error {}
func risky(_ n: Int) throws -> Int {
    if n < 0 { throw Oops() }
    return n * 2
}

print(try? risky(3), try? risky(-3), try! risky(4))
let value = (try? risky(-1)) ?? 0
print(value)
```

```output
Optional(6) nil 8
0
```

## `do`/`catch`

Each `catch` clause has a pattern; the first one that matches runs. A `catch` without a pattern
catches everything and binds the error as `error`.

```swift
enum ParseError: Error {
    case empty
    case invalid(String)
}
struct Other: Error {}

func parse(_ s: String) throws -> Int {
    if s.isEmpty { throw ParseError.empty }
    if s == "?" { throw Other() }
    guard let n = Int(s) else { throw ParseError.invalid(s) }
    return n
}

for s in ["12", "", "x", "?"] {
    do {
        print("parsed", try parse(s))
    } catch let e as ParseError {
        print("parse error:", e)
    } catch is Other {
        print("other error")
    } catch {
        print("unknown:", error)
    }
}
```

```output
parsed 12
parse error: empty
parse error: invalid("x")
other error
```

The patterns a `catch` can use:

- enum case patterns (`catch ParseError.invalid(let s)`, `catch .empty`), with typed or untyped
  `throws`: an untyped error is matched when it is that enum;
- `catch .a, .b`, and `where` clauses;
- `catch let e as T` and `catch is T`, also mixed with case patterns of a named error type in
  one `do` (`catch ParseError.empty` then `catch let e as ParseError`): clauses are tried in order;
- a catch-all.

```swift
enum ParseError: Error {
    case empty
    case invalid(String)
}

func parse(_ s: String) throws -> Int {
    if s.isEmpty { throw ParseError.empty }
    guard let n = Int(s) else { throw ParseError.invalid(s) }
    return n
}

for s in ["12", "", "x"] {
    do {
        print("parsed", try parse(s))
    } catch ParseError.invalid(let text) {
        print("not a number:", text)
    } catch {
        print("error:", error)
    }
}
```

```output
parsed 12
error: empty
not a number: x
```

An error that no clause matches goes on to the enclosing `do` or out of the throwing function.

Inside a catch-all, `error as? T`, `error is T` and `error as! T` test the error's type, for an
error type of the program or a Rust one such as `std.io.Error`:

```swift
enum ParseError: Error { case empty }

func readConfig() throws -> String {
    try std.fs.read_to_string("/no/such/file")
}

do {
    _ = try readConfig()
} catch {
    if let e = error as? std.io.Error {
        print("io:", e.kind())
    } else if error is ParseError {
        print("parse error")
    }
}
```

```output
io: entity not found
```

A cast to a type that can be copied gives a copy of the error. Many Rust errors, `std.io.Error`
among them, cannot be copied: the cast then gives the error to read (call its methods, print it),
not to keep after the `catch`.

When every `try` in a `do` body calls a function declared `throws(E)` with the same `E`, and the
body has no `throw` statement, the `do` throws `E`, as in Swift. A catch-all then binds `error` as
an `E`, so it can be switched over exhaustively:

```swift
enum BankError: Error {
    case insufficient(need: Int)
    case frozen
}

func withdraw(_ n: Int, from balance: Int) throws(BankError) -> Int {
    if n > balance { throw .insufficient(need: n - balance) }
    return balance - n
}

do {
    print(try withdraw(3, from: 10))
    print(try withdraw(15, from: 10))
} catch {
    switch error {
    case .insufficient(let need): print("need \(need) more")
    case .frozen: print("frozen")
    }
}
```

```output
7
need 5 more
```

A body that also throws other errors, or contains its own `throw`, catches `any Error`.

A `do`/`catch` in which every branch returns can be the last statement of a function:

```swift
enum E: Error { case bad }
func f(_ x: Int) throws(E) -> Int {
    if x < 0 { throw .bad }
    return x
}

func g(_ x: Int) -> Int {
    do {
        return try f(x)
    } catch {
        return -1
    }
}
print(g(1), g(-1))
```

```output
1 -1
```

## `Result`

`Result<T, E>` is Rust's `Result`. Build one with `.success(v)` and `.failure(e)`, and take it apart
with `switch` or `if case`. `get()` turns it back into a throwing call.

```swift
enum MathError: Error { case odd }

func half(_ n: Int) -> Result<Int, MathError> {
    if n % 2 != 0 { return .failure(.odd) }
    return .success(n / 2)
}

switch half(8) {
case .success(let v): print("ok", v)
case .failure(let e): print("error", e)
}
if case .failure(let e) = half(3) {
    print("error", e)
}
print(try? half(6).get())
```

```output
ok 4
error odd
Optional(3)
```

`Result { try … }` (or `Result(catching:)`) runs a throwing closure and captures its outcome as a
`Result<T, any Error>`. `Error` written as a type is `any Error`, so `Result<Int, Error>` holds any
error, and a concrete error stored in an `Error`, `Error?` or `[Error]` is boxed. Such values
copy like any other (they share the error): store a caught `error` in a property, keep a log of
them, cast one with `as?` (also an `Error?`), or throw it again, and `catch let e as E` still
matches its type. A failure that holds `any Error` prints the error's own description, without Swift's
`main.` type prefix.

```swift
enum NetError: Error { case timeout }

func load(_ ok: Bool) throws -> Int {
    if ok { return 1 }
    throw NetError.timeout
}
print(Result { try load(true) })
let failed: Result<Int, Error> = .failure(NetError.timeout)
print(failed)
if case .failure(let e) = Result(catching: { try load(false) }) {
    print("failed:", e)
}
print(Result<Int, NetError>.success(99))
```

```output
success(1)
failure(timeout)
failed: timeout
success(99)
```

The names that `.success(let v)` and `.failure(let e)` bind have the `Result`'s types, so a
failure holding `any Error` can be cast, to a class that conforms to `Error` too:

```swift
class Failure: Error {
    let code: Int
    init(code: Int) { self.code = code }
}
final class Timeout: Failure {}

func fetch(_ n: Int) throws -> Int {
    if n > 0 { throw Timeout(code: n) }
    return 0
}

switch Result<Int, any Error>(catching: { try fetch(7) }) {
case .success(let v): print("ok", v)
case .failure(let e):
    if let t = e as? Timeout { print("timeout", t.code) }
}
```

```output
timeout 7
```

A `Result` whose failure is a class (`Result<Int, Failure>`), like a `throws(Failure)` function,
passes its error on to an untyped `catch` with `try r.get()`, where `as?` gets the object back:

```swift
class Failure: Error {
    let code: Int
    init(code: Int) { self.code = code }
}

func check(_ n: Int) -> Result<Int, Failure> { n > 0 ? .success(n) : .failure(Failure(code: n)) }

func total() throws -> Int { try check(2).get() + 1 }
func broken() throws -> Int { try check(-4).get() }

do {
    print(try total())
    print(try broken())
} catch {
    print("failed:", (error as? Failure)?.code ?? 0)
}
```

```output
3
failed: -4
```

## Throwing closures and `rethrows`

A closure passed for a throwing function type may throw. A function declared `rethrows` throws only
what its closure arguments throw: a call with closures that cannot throw needs no `try`.

```swift
enum E: Error { case tooBig(Int) }

func applyAll(_ xs: [Int], _ f: (Int) throws -> Int) rethrows -> [Int] {
    var out: [Int] = []
    for x in xs {
        out.append(try f(x))
    }
    return out
}
func double(_ x: Int) -> Int { x * 2 }

print(applyAll([1, 2, 3]) { $0 + 1 }, applyAll([1, 2], double))
do {
    let r = try applyAll([1, 5, 3]) { x in
        if x > 4 { throw E.tooBig(x) }
        return x
    }
    print(r)
} catch E.tooBig(let v) {
    print("too big:", v)
}
```

```output
[2, 3, 4] [2, 4]
too big: 5
```

The standard library's algorithms that take a closure rethrow too: `map`, `compactMap`,
`flatMap`, `filter`, `forEach`, `reduce`, `reduce(into:)`, `sorted(by:)`, `sort(by:)`, `min(by:)`,
`max(by:)`, `allSatisfy`, `contains(where:)`, `first(where:)`, `firstIndex(where:)`,
`last(where:)`, `lastIndex(where:)`, `count(where:)`, `prefix(while:)`, `drop(while:)`,
`split(whereSeparator:)` (and its `maxSplits:` and `omittingEmptySubsequences:` forms),
`elementsEqual(_:by:)`, `starts(with:by:)`, `lexicographicallyPrecedes(_:by:)`, `removeAll(where:)`
and `partition(by:)`. Their closure may throw when the call is marked `try`. The first error stops
the algorithm, and the call throws it. The closure is not called again after that.

```swift
enum E: Error { case negative(Int) }
func check(_ x: Int) throws -> Int {
    if x < 0 { throw E.negative(x) }
    return x * 10
}

do {
    print(try [1, 2].map { try check($0) })
    print(try [3, 1, 2].sorted { try check($0) < check($1) })
    print(try [1, 2, 3].reduce(0) { try $0 + check($1) })
    print(try [3, -4, 5].filter { try check($0) > 0 })
} catch E.negative(let n) {
    print("negative:", n)
}
```

```output
[10, 20]
[1, 2, 3]
60
negative: -4
```

A call whose closure throws needs `try`, as in Swift:

```swift,fail
enum E: Error { case negative(Int) }
func check(_ x: Int) throws -> Int {
    if x < 0 { throw E.negative(x) }
    return x
}

func ordered(_ xs: [Int]) throws -> [Int] {
    xs.sorted { try check($0) < check($1) }
}
```

```error
call can throw but is not marked with 'try'
```

A closure that does not throw runs the algorithm as it did before: the throwing form is a separate
copy of the algorithm, chosen at compile time, so the plain calls cost nothing more. After an error,
`sort(by:)` leaves the array as it was. `partition(by:)` and `removeAll(where:)` leave it partly
done, as Swift does, though the order of the elements may differ from Swift's.

## Errors from Rust std

Rust std functions return a `Result`, so `try` works on them directly. In an untyped `throws`
function, and at top level, any std error is thrown as `any Error`; `catch let e as std.io.Error`
gets it back:

```swift
func load(_ path: String) throws -> String {
    try std.fs.read_to_string(path)
}
do {
    _ = try load("/no/such/file")
} catch let e as std.io.Error {
    print("io:", e.kind())
} catch {
    print(error)
}
```

```output
io: entity not found
```

A function with typed throws, `throws(AppError)`, can only throw an `AppError`. To use `try` on a
std call there, give `AppError` an initializer that takes the std error, unlabeled: `try` then
converts the error with it. Each such `init(_:)` of a type that conforms to `Error` works this way
(it is Rust's `From`):

```swift
enum AppError: Error {
    case io(std.io.ErrorKind)
    case badNumber(String)
    init(_ e: std.io.Error) { self = .io(e.kind()) }
    init(_ e: std.num.ParseIntError) { self = .badNumber(e.to_string()) }
}

func load(_ path: String) throws(AppError) -> String {
    try std.fs.read_to_string(path)
}
func number(_ s: String) throws(AppError) -> Int {
    let n: Int = try s.parse()
    return n
}

do {
    _ = try load("/no/such/file")
} catch .io(let kind) {
    print("io:", kind)
} catch {
    print(error)
}
do {
    _ = try number("4x")
} catch {
    print(error)
}
```

```output
io: entity not found
badNumber("invalid digit found in string")
```

Store what you need from the std error (`e.kind()`, `e.to_string()`) rather than the error itself:
many std errors, `std.io.Error` among them, cannot be copied, and every RustySwift enum can be.

Without such an initializer, the call is an error:

```swift,fail
enum AppError: Error { case failed }

func load(_ path: String) throws(AppError) -> String {
    try std.fs.read_to_string(path)
}
```

```error
`?` couldn't convert the error to `AppError`
```

## Traps

`fatalError`, `precondition`, `preconditionFailure`, `assert`, `assertionFailure` and the runtime
checks (overflow, `x!` on `nil`, an index out of range) stop the program with Swift's message, such
as `Fatal error: …`, `Precondition failed: …` or `Assertion failed: …`. Rust reports it with the
file and line of the call.

Their conditions and messages are `@autoclosure`s ([closures](closures.md#autoclosures)), as in
Swift: a message is built only when its check fails, so
`precondition(i < n, "index \(i) out of range")` costs a comparison when it holds.

`assert` and `assertionFailure` follow the build of *your program*, as in Swift. In a debug build
(the default of `rustyswiftc` and `rustyswift build`), they are checked. In an optimized build
(`-O`, `rustyswift build --release`), they are removed: neither the condition nor the message is
evaluated. `precondition`, `preconditionFailure` and `fatalError` are checked in every build. Swift
drops their messages under `-O`; RustySwift keeps them.

```swift,trap
func average(_ xs: [Double]) -> Double {
    assert(!xs.isEmpty, "average of no values")
    return xs.reduce(0, +) / Double(xs.count)
}
print(average([1, 2, 3]))
print(average([]))
```

```trap
Assertion failed: average of no values
```

`_trap(message)` is the trap underneath them. It stops the program with `message` exactly as
given. The standard library's RustySwift part (`stdlib/Assert.swift`) writes `fatalError`,
`precondition` and `assert` with it, since RustySwift code cannot invoke `panic!`. Your own
checks can use it too. With `@track_caller` on the function that calls `_trap`, the reported
location is that function's caller, as for `fatalError`:

```swift,trap
@track_caller
func require(_ ok: Bool, _ why: String) {
    if !ok { _trap("Requirement failed: \(why)") }
}
let stock = 3
require(stock >= 0, "stock is never negative")
require(stock > 5, "only \(stock) left")
```

```trap
Requirement failed: only 3 left
```

## Not supported

- A trap (`fatalError`, an overflow, `x!` on `nil`, an index out of range) is not an error: it
  cannot be caught, and it stops the program, as in Swift.

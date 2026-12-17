// A Rust attribute macro (derive_hello/lib.rs `#[traced]`) on functions and methods, a path
// attribute, and Swift's own attributes, which are accepted and ignored.
import derive_hello

@traced
func greet(_ name: String) -> String {
    "hello, \(name)"
}

@traced("square of a number")
func square(_ n: Int) -> Int { n * n }

struct Counter {
    var n: Int
    @derive_hello.traced
    mutating func bump() { n += 1 }
}

@discardableResult
@inline(__always)
func twice(_ n: Int) -> Int { n * 2 }

@inlinable
@must_use
func half(_ n: Int) -> Int { n / 2 }

print(greet("ann"))
print(square(4))
var c = Counter(n: 0)
c.bump()
print(c.n, twice(2), half(8))

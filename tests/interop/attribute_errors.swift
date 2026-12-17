// Attributes rustyswift rejects before rustc runs: a Rust attribute where it cannot go, and a
// `@derive` argument that is not a trait name.
import derive_hello

// error: attribute `@traced` is not supported on an extension
@traced
extension Int {
    func double() -> Int { self * 2 }
}

// error: `@derive` takes the names of the traits to derive
@derive(Debug, rename: "x")
struct S {}

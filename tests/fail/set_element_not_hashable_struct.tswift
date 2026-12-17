// error: type `S` does not conform to protocol `Hashable`
// error: type `Eq` does not conform to protocol `Hashable`
// not-error: Equatable`
// A struct that is `Equatable` but not `Hashable` in a `Set` (#402): rustc's error, which names
// `Hashable`. A type of the program named like a Rust trait (`Eq`) keeps its name.
struct S: Equatable {
    var x = 1
}

let u: Set<S> = [S()]

struct Eq: Equatable {
    var y = 0
}

let v = Set([Eq()])

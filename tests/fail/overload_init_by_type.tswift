// Initializers overloaded by parameter type are supported (#326), except with the labels of a
// protocol's `init` requirement (witnessed by its labels) and with one signature twice.
// error: initializers `init(_:)` of `A` differ only in parameter types
// error: a protocol's `init` requirement is witnessed by its labels
// error: invalid redeclaration of `init(_:)`
// not-error: of `Q`
protocol Make { init(_ x: Int) }
struct A: Make {
    init(_ x: Int) {}
    init(_ x: String) {}
}
struct P {
    init(_ x: Int) {}
    init(_ x: String) {}
    init(_ y: Int) {}
}
struct Q {
    init(_ x: Int) {}
    init(_ x: String) {}
}

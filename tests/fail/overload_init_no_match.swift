// A construction no overloaded initializer takes lists the candidates (#326).
// error: no exact matches in call to `Q.init(_:)`
// error: found candidate with parameter types (Int)
// error: found candidate with parameter types (String)
// error: no initializer `Q(x:)` matches this call
// error: available: init(_:)
struct Q {
    init(_ x: Int) {}
    init(_ x: String) {}
}
let q = Q(true)
let r = Q(1, 2)
let s = Q(x: 1)

// A misspelled protocol in a conformance or a bound, and a type that is not a protocol where
// one is expected: protocol wording, not Rust's trait one.
// error: cannot find type `Shap` in scope
// error: cannot find type `Equatabl` in scope
// error: expected a protocol, found builtin type `Int`
// not-error: trait
struct Sq: Shap {
    var side: Double
}
func f<T: Equatabl>(_ x: T) {}
func g(_ x: some Int) {}
print(Sq(side: 2).side)

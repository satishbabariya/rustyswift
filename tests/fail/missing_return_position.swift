// A function whose body can end without a `return`: one error per function, at the closing
// brace, or at the last statement when that is an expression, as Swift reports it.
// error: missing_return_position.swift:9:1
// error: missing return in global function expected to return `String`
// error: missing_return_position.swift:15:5
// error: missing return in instance method expected to return `Int`
func sign(_ x: Int) -> String {
    if x > 0 { return "positive" } else if x < 0 { return "negative" }
}
struct Box {
    var v: Int
    func doubled() -> Int {
        let d = v * 2
        print(d)
    }
}
func never(_ x: Int) -> Int {
    if x > 0 { return x }
    fatalError("negative")
}
print(sign(1), Box(v: 1).doubled(), never(1))

// `+=` and `+` on arrays and strings are the runtime's concatenation traits: an operand of
// another element type is Swift's "binary operator" error, without the runtime's list of the
// types it can join.
// error: binary operator `+=` cannot be applied to operands of type `[Int]` and `[String]`
// not-error: SwiftConcat
// not-error: rustyswift_rt
var ids: [Int] = [1, 2]
let names = ["a", "b"]
ids += names
print(ids)

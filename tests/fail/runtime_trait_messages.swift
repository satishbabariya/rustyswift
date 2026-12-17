// The runtime's helper traits never reach a diagnostic (#317).
let xs = [1, 2, 3]
let i: Int? = 1
print(xs[i])
print(Double(i))
print([1.5].joined(separator: ","))
// error: cannot subscript a value of type `[Int]` with an argument of type `Int?`
// error: no exact matches in call to initializer of `Double`
// error: `joined` needs a sequence of strings
// not-error: SubscriptGet
// not-error: ConvertFrom
// not-error: StrPiece

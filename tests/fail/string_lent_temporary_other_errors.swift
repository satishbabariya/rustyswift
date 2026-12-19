// A lent temporary kept in a `let` is stored in a hidden variable only once the program
// type-checks; the program's own error is reported, and nothing about the temporary (#427)
let csv = "a;b"
let sep = ";"
let it = csv.split("\(sep)")
let n: Int = sep
print(it.count(), n)
// error: expected `Int`, found `String`
// not-error: temporary value
// not-error: __lent

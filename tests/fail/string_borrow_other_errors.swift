// A `String` that rustc wants borrowed is lent, and the program is checked again: the other
// errors are reported once, and the lent call reports none (#427)
let csv = "a,b"
var out = String.new()
out.push_str(csv)
let n: Int = csv
// error: expected `Int`, found `String`
// not-error: pass `borrow csv`
// not-error: 5 | out.push_str

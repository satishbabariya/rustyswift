// A `String` passed to a Rust function by its path is lent when rustc wants a borrow, and the
// program is checked again: the other errors are reported once, and the lent call reports
// none (#427)
let dir = "/tmp"
let p = std.path.Path.new(dir)
let n: Int = dir
print(p, n)
// error: expected `Int`, found `String`
// not-error: pass `borrow dir`
// not-error: 5 | let p
// not-error: &_

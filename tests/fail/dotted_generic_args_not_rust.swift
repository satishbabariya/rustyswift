// generic arguments after a dotted name that is not a Rust path (#442)
// error: generic arguments after a dotted name are supported on a Rust path
struct Box<T> { var v: T }
let b = Box(v: 1)
let f = b.v<Int>()

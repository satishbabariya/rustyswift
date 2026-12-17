// error: cannot find function `inserts(_:at:)` in this scope
// error: a function with a similar name exists: `insert(_:at:)`
// error: this method takes 0 arguments but 1 argument was supplied
// not-error: insert__
// not-error: ts_count
// not-error: rustyswift-rt
// not-error: sequence.rs
// not-error: {integer}
func insert(_ x: Int, at i: Int) { print(x, i) }
inserts(1, at: 2)
let xs = [1, 2, 3]
let c = xs.count(5)

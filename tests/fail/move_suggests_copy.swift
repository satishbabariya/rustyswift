// flags: --no-implicit-copies
// (the explicit model; with implicit copies this compiles: tests/run/implicit_copies_default.swift)
// error: borrow of moved value: `xs`
// error: has type `[Int]`, which is not `Copyable`
// error: declaring this parameter `borrowing`
// error: let n = sum(copy xs)
// not-error: .clone()
// not-error: Vec<i64>
// not-error: Copy` trait
// not-error: alloc/src
// not-error: deref
func sum(_ v: [Int]) -> Int { v.count }
let xs = [1, 2]
let n = sum(xs)
print(n, xs.count)

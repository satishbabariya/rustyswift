// A failing `#assert_eq` stops the program with Rust's message (#427).
// trap: assertion `left == right` failed: totals differ
let xs = [1, 2, 3]
print("before")
#assert_eq(xs.reduce(0, +), 7, "totals differ")
print("not reached")

// error: comparison operators cannot be chained
// error: `a < b && b < c`
// not-error: borrowing borrowing
// The note's example keeps its `&&` (#427).
let n = 1
let m = 2
print(n < m < 3)

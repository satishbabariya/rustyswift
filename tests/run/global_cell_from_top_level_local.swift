let a = [1, 2]
let b = a.count
func f() { print(b) }
f()
let words = ["ab", "cd"]
let grid = words.map(Array.init)
let sizes = Set(words.map(\.count))
func show() { print(grid, sizes, b + grid.count) }
show()

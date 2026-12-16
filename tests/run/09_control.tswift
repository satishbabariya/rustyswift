var i = 0
repeat {
    i += 1
    if i == 2 { continue }
    if i > 4 { break }
    print("r\(i)")
} while i < 10

outer: for a in 0..<3 {
    for b in 0..<3 {
        if b == 2 { continue outer }
        if a == 2 { break outer }
        print("\(a)\(b)")
    }
}

var grid = [[0, 0], [0, 0]]
grid[1][0] = 5
print(grid)

let t = (1, "one")
print(t.0, t.1)
let (n, word) = t
print(n + 1, word)
let msg = i > 3 ? "big" : "small"
print(msg)

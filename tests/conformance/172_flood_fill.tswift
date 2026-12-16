// Grid algorithms: a character map as [[Character]], connected regions labelled with an
// iterative breadth-first flood fill over an array queue, region sizes, and a rendered label map.
let map = [
    "##..#",
    "#..##",
    "..#..",
    "##..#",
]
let grid = map.map { Array($0) }
let rows = grid.count
let cols = grid[0].count
var label = Array(repeating: Array(repeating: 0, count: cols), count: rows)
var sizes: [Int] = []
for r in 0..<rows {
    for c in 0..<cols where grid[r][c] == "#" && label[r][c] == 0 {
        let id = sizes.count + 1
        var queue = [(r, c)]
        label[r][c] = id
        var head = 0
        while head < queue.count {
            let (y, x) = queue[head]
            head += 1
            for (dy, dx) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                let ny = y + dy
                let nx = x + dx
                if ny >= 0 && ny < rows && nx >= 0 && nx < cols && grid[ny][nx] == "#" && label[ny][nx] == 0 {
                    label[ny][nx] = id
                    queue.append((ny, nx))
                }
            }
        }
        sizes.append(queue.count)
    }
}
print(sizes, sizes.max()!)
for r in 0..<rows {
    print(String(label[r].map { $0 == 0 ? "." : Character(String($0)) }))
}

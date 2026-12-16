var grid = [[1, 2], [3, 4]]
grid[0].append(9)
grid[1].insert(0, at: 0)
print(grid)
var groups: [String: [String]] = [:]
for w in ["apple", "avocado", "banana"] {
    groups[String(w.prefix(1)), default: []].append(w)
}
print(groups["a"]!, groups["b"]!, groups.count)
var scores: [String: [Int]] = ["x": [3, 1, 2]]
scores["x"]!.sort()
print(scores["x"]!)
struct Stack {
    var items: [Int] = []
    mutating func push(_ x: Int) { items.append(x) }
}
var stacks = [Stack(), Stack()]
stacks[1].push(7)
stacks[1].items.append(8)
print(stacks[1].items, stacks[0].items.count)
let fixed = [[5, 6]]
print(fixed[0].count)

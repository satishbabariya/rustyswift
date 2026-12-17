// Nested collections of structs mutated in place: array of structs holding arrays of structs,
// dictionary values that are arrays and structs, compound assignment through several levels.
struct Task {
    var title: String
    var done = false
    var hours: Int
}

struct Project {
    var name: String
    var tasks: [Task] = []
    var tags: [String: Int] = [:]

    var remaining: Int {
        tasks.filter { !$0.done }.reduce(0) { $0 + $1.hours }
    }
}

var projects = [
    Project(name: "web", tasks: [Task(title: "login", hours: 5), Task(title: "css", hours: 3)]),
    Project(name: "api", tasks: [Task(title: "auth", hours: 8)]),
]
projects[0].tasks[1].done = true
projects[0].tasks[0].hours += 2
projects[1].tasks.append(Task(title: "docs", hours: 1))
projects[1].tasks[0].title += " v2"
projects[0].tags["urgent", default: 0] += 1
projects[0].tags["urgent", default: 0] += 1
projects[1].tags["later"] = 5
for i in projects.indices {
    projects[i].tasks.sort { $0.hours < $1.hours }
}
for p in projects {
    print(p.name, p.remaining, p.tasks.map { "\($0.title):\($0.hours)\($0.done ? "✓" : "")" }, p.tags.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
}

var board: [String: [Task]] = [:]
board["todo", default: []].append(Task(title: "a", hours: 1))
board["todo", default: []].append(Task(title: "b", hours: 2))
board["doing"] = [Task(title: "c", hours: 3)]
board["todo"]![0].done = true
board["doing"]?[0].hours *= 10
if var moved = board["todo"]?.removeFirst() {
    moved.title = moved.title.uppercased()
    board["done", default: []].append(moved)
}
for key in board.keys.sorted() {
    print(key, board[key]!.map { "\($0.title)/\($0.hours)/\($0.done)" })
}

var grid = Array(repeating: Array(repeating: 0, count: 4), count: 3)
for r in 0..<3 {
    for c in 0..<4 {
        grid[r][c] = r * 4 + c
    }
}
grid[1].reverse()
grid[2][grid[2].count - 1] += 100
grid.swapAt(0, 2)
print(grid)
print(grid.map { $0.reduce(0, +) }, grid.flatMap { $0 }.filter { $0 % 5 == 0 })

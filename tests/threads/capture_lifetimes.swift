// A value a task captures at its last use lives until the end of the scope that declared it, as
// in Swift, not until the task finishes: a `weak` reference elsewhere still sees the objects
// after the tasks end, on any worker.

final class Item: Sendable {
    let n: Int
    init(n: Int) { self.n = n }
}

final class Watch {
    weak var item: Item?
    init(_ i: Item) { item = i }
}

func run() async -> [String] {
    var out: [String] = []
    var first: Item? = Item(n: 1)
    let watch = Watch(first!)
    let items = [first!, Item(n: 2)]
    let total = await Task.detached { items.reduce(0) { $0 + $1.n } }.value
    first = nil
    out.append("total=\(total) alive=\(watch.item != nil)")
    let sums = await withTaskGroup(of: Int.self) { group in
        for k in 0..<8 {
            let local = Item(n: k)
            let w = Watch(local)
            group.addTask { local.n * 10 }
            if w.item == nil { print("released early") }
        }
        var s = 0
        for await v in group { s += v }
        return s
    }
    out.append("group=\(sums)")
    return out
}

for line in await run() { print(line) }

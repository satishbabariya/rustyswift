// #272: the type of withTaskGroup is its body's result, so `results.count` is the array's
// count even though a struct has a stored property named `count`.
struct Order {
    let id: Int
    let count: Int
}
let orders = [Order(id: 0, count: 1), Order(id: 1, count: 2)]
let results = await withTaskGroup(of: (Int, String).self) { group in
    for order in copy orders {
        group.addTask { (order.id, "ok") }
    }
    var all: [(Int, String)] = []
    for await r in group {
        all.append(r)
    }
    return all
}
print(results.count)
let total = await withTaskGroup(of: Int.self, returning: Int.self) { group in
    for o in copy orders { group.addTask { o.count } }
    var sum = 0
    for await c in group { sum += c }
    return sum
}
print(total, orders.count)

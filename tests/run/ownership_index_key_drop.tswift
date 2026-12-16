// #264: the index of a mutating subscript access is computed before the array is borrowed.
var rows: [[Int]] = [[]]
rows[rows.count - 1].append(1)
rows.append([])
rows[rows.count - 1].append(2)
rows[rows.count - 1] += [3]
rows[rows.count - 1][rows.count - 2] = 9
print(rows)

// #259: reading `d[k, default: v]` leaves `k` usable.
var state: [String: Int] = [:]
var order: [String] = []
for m in ["x", "y", "x"] {
    let s = state[m, default: 0]
    state[m] = s + 1
    order.append(m)
}
print(state["x"]!, state["y"]!, order)

// #257: a class method named `drop(_:)` is the user's method, not `Drop::drop`.
final class Stack {
    var items: [Int] = [1, 2, 3, 4, 5]
    func drop(_ n: Int) -> Int {
        items.removeLast(n)
        return items.count
    }
}
let s = Stack()
print(s.drop(2), s.items)
struct Queue {
    var items = [1, 2, 3]
    mutating func drop(_ n: Int) { items.removeFirst(n) }
}
var q = Queue()
q.drop(1)
print(q.items)

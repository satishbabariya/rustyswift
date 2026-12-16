struct Stack<T> {
    var items: [T] = []
    static func of(_ x: T) -> Stack<T> { Stack(items: [x]) }
    static func of(_ xs: [T]) -> Stack<T> { Stack(items: xs) }
    mutating func push(_ x: T) { items.append(x) }
    mutating func push(_ xs: [T]) { items += xs }
}
var s = Stack<Int>.of(1)
s.push(2); s.push([3, 4])
print(s.items, Stack<String>.of(["a", "b"]).items)

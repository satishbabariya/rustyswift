struct Stack<Element> {
    var items: [Element]

    mutating func push(_ item: Element) {
        items.append(item)
    }

    mutating func pop() -> Element? {
        items.popLast()
    }

    var isEmpty: Bool { items.isEmpty }
}

func largest<T: Comparable>(_ a: T, _ b: T) -> T {
    a > b ? a : b
}

var s = Stack<Int>(items: [])
s.push(1)
s.push(2)
s.push(3)
while let top = s.pop() {
    print(top)
}
print(s.isEmpty)
print(largest(3, 9))
print(largest("apple", "pear"))

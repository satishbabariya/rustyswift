// A singly linked list and a generic stack, both built from classes.

final class Node {
    let value: Int
    var next: Node?

    init(value: Int, next: Node?) {
        self.value = value
        self.next = next
    }
}

final class LinkedList: CustomStringConvertible {
    var head: Node? = nil
    var count = 0

    func push(_ value: Int) {
        head = Node(value: value, next: head)
        count += 1
    }

    func pop() -> Int? {
        guard let node = head else { return nil }
        head = node.next
        count -= 1
        return node.value
    }

    var description: String {
        var parts: [String] = []
        var cursor = head
        while let node = cursor {
            parts.append(String(node.value))
            cursor = node.next
        }
        return "[" + parts.joined(separator: " -> ") + "]"
    }
}

final class Stack<Element> {
    var items: [Element] = []

    func push(_ item: Element) {
        items.append(item)
    }

    func pop() -> Element? {
        items.popLast()
    }

    var isEmpty: Bool { items.isEmpty }
}

func run() {
    let list = LinkedList()
    for i in 1...4 {
        list.push(i * 10)
    }
    print(list, list.count)
    if let top = list.pop() {
        print("popped \(top)")
    }
    print(list)
    print(list.pop() ?? -1, list.count)

    let words = Stack<String>()
    words.push("a")
    words.push("b")
    print(words, words.pop() ?? "-", words.isEmpty)
    let empty = LinkedList()
    print(empty, empty.pop() == nil)
}

run()

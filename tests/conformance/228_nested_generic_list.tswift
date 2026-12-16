// Ownership: `borrowing` and `copy` (valid Swift 5.9+) read the list without consuming it.
// A generic linked list whose node and cursor types are nested and use the list's element
// type. `Node` and `Cursor` are written unqualified inside `LinkedList<Element>` and as
// `LinkedList<Int>.Cursor` outside; an extension adds another nested type.
final class LinkedList<Element> {
    final class Node {
        let value: Element
        var next: Node?

        init(_ value: Element, next: Node?) {
            self.value = value
            self.next = next
        }
    }

    struct Cursor {
        let values: [Element]
        var index = 0

        mutating func advance() -> Element? {
            guard index < values.count else { return nil }
            index += 1
            return values[index - 1]
        }
    }

    var head: Node?
    var count = 0

    func push(_ value: Element) {
        head = Node(value, next: head)
        count += 1
    }

    func cursor() -> Cursor {
        var values: [Element] = []
        var n = head
        while let current = n {
            values.append(current.value)
            n = current.next
        }
        return Cursor(values: values)
    }
}

extension LinkedList {
    struct Stats {
        let count: Int
        let first: Element?
    }

    func stats() -> Stats {
        Stats(count: count, first: head?.value)
    }
}

func values(_ list: borrowing LinkedList<Int>) -> [Int] {
    var c = list.cursor()
    var out: [Int] = []
    while let v = c.advance() {
        out.append(v)
    }
    return out
}

let numbers = LinkedList<Int>()
for n in [3, 1, 4, 1, 5] {
    numbers.push(n)
}
print(values(numbers))
let s = numbers.stats()
print(s.count, s.first ?? -1)

var cursor: LinkedList<Int>.Cursor = numbers.cursor()
_ = cursor.advance()
print(cursor.advance() ?? -1)

let words = LinkedList<String>()
words.push("world")
words.push("hello")
var wc = words.cursor()
var sentence: [String] = []
while let w = wc.advance() {
    sentence.append(w)
}
print(sentence.joined(separator: " "), words.stats().first ?? "")

let lone = LinkedList<Int>.Node(9, next: nil)
print(lone.value, lone.next == nil)

// Generic classes: a shared generic box, a generic stack class with a constrained extension.
final class Ref<T> {
    var value: T

    init(_ value: T) {
        self.value = value
    }

    func update(_ f: (T) -> T) {
        value = f(value)
    }

    func map<U>(_ f: (T) -> U) -> Ref<U> {
        Ref<U>(f(value))
    }
}

final class Stack<Element> {
    private var items: [Element] = []

    var count: Int { items.count }

    func push(_ x: Element) {
        items.append(x)
    }

    func pop() -> Element? {
        items.popLast()
    }

    func peek() -> Element? {
        items.last
    }
}

extension Stack where Element: Comparable {
    func largest() -> Element? {
        items.max()
    }
}

let r = Ref(10)
let r2 = copy r
r.update { $0 * 3 }
r2.update { $0 + 1 }
print(r.value, r2.value)
let s = r.map { "v\($0)" }
s.value += "!"
print(s.value)

let list = Ref([1, 2])
list.value.append(3)
list.value[0] = 100
print(list.value, list.value.count)

let st = Stack<String>()
for w in ["pear", "apple", "fig"] {
    st.push(w)
}
print(st.count, st.peek()!, st.largest()!)
let alias = copy st
alias.push("zebra")
print(st.count, st.largest()!)
var popped: [String] = []
while let x = st.pop() {
    popped.append(x)
}
print(popped, alias.count, alias.peek() == nil)

let nums = Stack<Int>()
nums.push(3)
nums.push(9)
nums.push(4)
print(nums.largest()!, nums.pop()!, nums.count)

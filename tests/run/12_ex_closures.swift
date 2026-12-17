// Generics, closures, trailing closures, ranges, dictionaries and string interpolation.

struct Stack<Element> {
    var items: [Element] = []

    mutating func push(_ item: consuming Element) {
        items.append(item)
    }

    mutating func pop() -> Element? {
        items.popLast()
    }

    var isEmpty: Bool { items.isEmpty }
}

extension Stack where Element: Equatable {
    func contains(_ x: borrowing Element) -> Bool {
        items.contains(where: { $0 == x })
    }
}

func applyTwice<T>(_ value: T, _ f: (T) -> T) -> T {
    f(f(value))
}

func makeCounter(start: Int, step: Int = 1) -> () -> Int {
    var count = start
    return {
        count += step
        return count
    }
}

let squares = (1...10).map { $0 * $0 }
let evens = squares.filter { x in x % 2 == 0 }
let total = evens.reduce(0) { acc, x in acc + x }
let labels = evens.map { (n: Int) -> String in
    "n=\(n)"
}
print("squares: \(squares), even sum: \(total), labels: \(labels.count)")

var stack = Stack<Int>()
for i in 0..<5 {
    stack.push(i * 10)
}
while let top = stack.pop() {
    if top == 20 { continue }
    print("popped \(top)")
}

let doubled = applyTwice(3) { $0 * 2 }
var counter = makeCounter(start: 10, step: 5)
print("doubled: \(doubled), counter: \(counter())")

var ages: [String: Int] = [:]
ages["ann"] = 31
ages["bob"] = 27
let names = ["ann", "bob", "cy"]
for name in names.iter() {
    let age = ages[name] ?? 0
    let kind = if age >= 30 { "senior" } else { "junior" }
    print("\(name) is \(age) (\(kind)) — \("nested \("deep")")")
}

let message = """
    Report:
      total = \(total)
    done
    """
print(message)
let raw = #"a raw \string with "quotes" and \#(total)"#
let ch: Character = 'x'
let mask = 0xFF & ~0b1010 | 1 << 4
let tuple = (first: 1, second: (2, 3))
print(raw, ch, mask, tuple.second.1, tuple.0)

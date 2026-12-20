// `is` and `as` patterns inside other patterns: in `if case`, `guard case`, `while case`, and
// `switch` cases (tuples, optionals, enum payloads).
protocol Shape {
    func area() -> Double
}

struct Square: Shape {
    var side: Double
    func area() -> Double { side * side }
}

enum Message {
    case value(Any)
    case pair(Any, Any)
}

let pairs: [(Any, Int)] = [(1, 2), ("a", 3), (Square(side: 2), 4), (2.5, 2)]
for p in pairs {
    switch p {
    case (is Int, 2): print("an Int, and 2")
    case (let s as String, let n): print("a String", s, n)
    case (let sh as any Shape, _): print("a shape of area", sh.area())
    default: print("something else")
    }
}

let opt: Any? = 5
if case .some(is Int) = opt { print("some Int") }
if case .some(let s as String) = opt { print("some String", s) } else { print("not a String") }

let tup: (Any, Any) = ("k", 9)
if case (let k as String, let v as Int) = tup, v > 5 { print("key", k, "value", v) }
if case let s as String = tup.0 { print("a String at the top:", s) }
if case is Int = tup.1 { print("an Int at the top") }

func number(_ x: Any?) -> String {
    guard case .some(let n as Int) = x else { return "none" }
    return "n = \(n)"
}
print(number(3), number("s"), number(nil))

var queue: [Any] = ["x", 1, 2]
while case .some(is String) = queue.first {
    print("dropping", queue.removeFirst())
}
print(queue.count)

for m in [Message.value(3), .value("v"), .pair(1, "b")] {
    switch m {
    case .value(is Int): print("value: an Int")
    case .value(let s as String): print("value: the String", s)
    case .pair(_, let b as String): print("pair ending in", b)
    default: print("other message")
    }
}

for case (is Int, let n) in pairs {
    print("paired with an Int:", n)
}
for case (let s as String, _) in pairs where s.count == 1 {
    print("a one-letter String:", s)
}
for p in pairs {
    switch p {
    case (let s as String, _) where s.count > 3: print("a long String")
    case (is Int, let n) where n > 2: print("an Int and more than 2")
    case (let d as Double, let n) where d > Double(n): print("a Double above", n)
    default: print("no match")
    }
}

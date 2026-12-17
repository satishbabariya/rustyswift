// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Members that take or return closures, on `any P` and in class hierarchies (#360).

protocol Visitor {
    var name: String { get }
    func visit(_ f: (Int) -> Void)
    func transform(_ f: (Int) -> Int) -> Int
    func keep(_ f: @escaping (Int) -> Int)
    func counter() -> () -> Int
}

extension Visitor {
    func total() -> Int {
        var t = 0
        visit { t += $0 }
        return t
    }
}

struct Digits: Visitor {
    let name = "digits"
    func visit(_ f: (Int) -> Void) { f(1); f(2); f(3) }
    func transform(_ f: (Int) -> Int) -> Int { f(10) }
    func keep(_ f: @escaping (Int) -> Int) { print("kept", f(5)) }
    func counter() -> () -> Int {
        var n = 0
        return { n += 1; return n }
    }
}

final class Single: Visitor {
    let name = "single"
    let value: Int
    init(_ value: Int) { self.value = value }
    func visit(_ f: (Int) -> Void) { f(value) }
    func transform(_ f: (Int) -> Int) -> Int { f(value) }
    func keep(_ f: @escaping (Int) -> Int) { print("kept", f(value)) }
    func counter() -> () -> Int {
        let v = value
        return { v * 2 }
    }
}

func report<V: Visitor>(_ v: V) -> String { "\(v.name) \(v.total())" }

let visitors: [any Visitor] = [Digits(), Single(7)]
for v in borrow visitors {
    var seen: [Int] = []
    v.visit { seen.append($0) }
    print(v.name, seen, v.total(), v.transform { $0 + 1 })
    v.keep { $0 * 100 }
    let c = v.counter()
    print(c(), c())
}
print(report(Digits()))

// a class hierarchy
class Node {
    let value: Int
    init(_ value: Int) { self.value = value }
    func each(_ f: (Int) -> Void) { f(value) }
    func sum() -> Int {
        var t = 0
        each { t += $0 }
        return t
    }
    func onChange(_ f: @escaping (String) -> Void) { f("node \(value)") }
    func next() -> () -> Int {
        var n = value
        return { n += 1; return n }
    }
}

class Branch: Node {
    let children: [Int]
    init(_ value: Int, _ children: [Int]) {
        self.children = children
        super.init(value)
    }
    override func each(_ f: (Int) -> Void) {
        super.each(f)
        for c in children { f(c) }
    }
}

final class Root: Branch {
    override func onChange(_ f: @escaping (String) -> Void) { f("root!") }
}

let nodes: [Node] = [Node(1), Branch(2, [3, 4]), Root(5, [6])]
for n in borrow nodes {
    var seen: [Int] = []
    n.each { seen.append($0) }
    n.onChange { print($0) }
    let step = n.next()
    print(seen, n.sum(), step(), step())
}

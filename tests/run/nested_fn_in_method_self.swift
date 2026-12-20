// Nested functions in methods that use `self` or members (recursive, or only called): in a
// struct (`mutating` too), a class, an enum and an extension, calling one another.
struct Tree<T: Comparable> {
    var items: [T]
    var visits = 0
    func pairs(below limit: T) -> [[T]] {
        var acc: [[T]] = []
        func build(_ i: Int, _ cur: [T]) {
            if i == items.count {
                if cur.count == 2 { acc.append(cur) }
                return
            }
            build(i + 1, cur)
            if items[i] < limit { build(i + 1, cur + [self.items[i]]) }
        }
        build(0, [])
        return acc
    }
    mutating func countDown(_ n: Int) -> Int {
        func go(_ k: Int) -> Int {
            if k == 0 { return 0 }
            visits += 1
            return 1 + go(k - 1)
        }
        return go(n)
    }
}
final class Grid {
    let w: Int, h: Int
    var cells: [Bool]
    init(w: Int, h: Int, walls: [Int]) {
        self.w = w; self.h = h
        cells = Array(repeating: false, count: w * h)
        for x in walls { cells[x] = true }
    }
    func isWall(_ i: Int) -> Bool { cells[i] }
    func region(from start: Int) -> Int {
        var seen = Set<Int>()
        func fill(_ i: Int) {
            if i < 0 || i >= w * h || seen.contains(i) || isWall(i) { return }
            seen.insert(i)
            if i % w > 0 { fill(i - 1) }
            if i % w < w - 1 { fill(i + 1) }
            fill(i - w)
            fill(i + w)
        }
        fill(start)
        return seen.count
    }
}
enum Expr {
    case num(Int), add(Int, Int)
    func depth(_ n: Int) -> Int {
        func walk(_ k: Int) -> Int { k == 0 ? Self.base(self) : walk(k - 1) + 1 }
        return walk(n)
    }
    static func base(_ e: Expr) -> Int { if case .num(let v) = e { return v }; return -1 }
}
var t = Tree(items: [3, 1, 4])
print(t.pairs(below: 4), t.countDown(5), t.visits)
let g = Grid(w: 4, h: 3, walls: [1, 5, 9])
print(g.region(from: 0), g.region(from: 3))
print(Expr.num(7).depth(3), Expr.add(1, 2).depth(1))
struct Counter {
    var log: [String] = []
    var n = 0
    mutating func bump() { n += 1 }
    mutating func run(_ depth: Int) -> Int {
        var calls = 0
        func step(_ d: Int) {
            calls += 1
            bump()
            if d > 0 {
                log.append("d\(d)")
                step(d - 1)
            }
        }
        step(depth)
        return calls
    }
    func render() -> String {
        func part(_ i: Int) -> String { i >= log.count ? "" : log[i] + (i + 1 < log.count ? "," : "") + part(i + 1) }
        func outer(_ k: Int) -> String { k == 0 ? part(0) : "(" + outer(k - 1) + ")" }
        return outer(2)
    }
}
final class Node {
    let value: Int
    var children: [Node] = []
    init(_ v: Int, _ kids: [Node] = []) { value = v; children = kids }
    func sum() -> Int {
        func visit(_ n: Node) -> Int { n.value + n.children.reduce(0) { $0 + visit($1) } }
        return visit(self)
    }
    func describe() -> String {
        var parts: [String] = []
        func walk(_ n: Node, _ depth: Int) {
            parts.append(String(repeating: "-", count: depth) + "\(n.value)/\(value)")
            for c in n.children { walk(c, depth + 1) }
        }
        walk(self, 0)
        return parts.joined(separator: " ")
    }
}
var counter = Counter()
print(counter.run(3), counter.n, counter.log, counter.render())
let tree = Node(1, [Node(2, [Node(4)]), Node(3)])
print(tree.sum(), tree.describe())
extension Counter {
    func summary() -> String {
        func label() -> String { "n=" + render() }
        return label()
    }
    func shout() -> String {
        func loud() -> String { render().uppercased() }
        func partOnce() -> String { loud() + "!" }
        return partOnce()
    }
}
print(counter.summary(), counter.shout())
struct Small { var n = 2
  func render() -> String { "r\(n)" }
  func summary() -> String { func label() -> String { "n=" + render() }; return label() }
  func s2() -> String { func lab() -> String { "n=\(n)" }; return lab() } }
print(Small().summary(), Small().s2())

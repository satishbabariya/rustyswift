// A recursive nested function inside a method that captures the method's locals and
// parameters (but not `self`), in a struct, a class and a generic type; and one whose own
// loop variable reuses the name of an earlier loop variable of the enclosing function.
final class Node {
    var kids: [Character: Node] = [:]
    var word = false
}
struct Trie {
    let root = Node()
    func insert(_ w: String) {
        var n = root
        for c in w {
            if let k = n.kids[c] { n = k } else { let k = Node(); n.kids[c] = k; n = k }
        }
        n.word = true
    }
    func complete(_ prefix: String, limit: Int) -> [String] {
        var n = root
        for c in prefix {
            guard let k = n.kids[c] else { return [] }
            n = k
        }
        var out: [String] = []
        func walk(_ node: Node, _ acc: String) {
            if out.count >= limit { return }
            if node.word { out.append(acc) }
            for c in node.kids.keys.sorted() { walk(node.kids[c]!, acc + String(c)) }
        }
        walk(n, prefix)
        return out
    }
}
final class Counter {
    var total = 0
    func countDown(from n: Int, step: Int) -> [Int] {
        var seen: [Int] = []
        func go(_ k: Int) {
            if k < 0 { return }
            seen.append(k)
            go(k - step)
        }
        go(n)
        total += seen.count
        return seen
    }
}
struct Tree<T: Comparable> {
    var items: [T]
    func pairs(below limit: T) -> [[T]] {
        let xs = items
        var acc: [[T]] = []
        func build(_ i: Int, _ cur: [T]) {
            if i == xs.count {
                if cur.count == 2 { acc.append(cur) }
                return
            }
            build(i + 1, cur)
            if xs[i] < limit { build(i + 1, cur + [xs[i]]) }
        }
        build(0, [])
        return acc
    }
}
let t = Trie()
for w in ["car", "cart", "care", "cat", "dog"] { t.insert(w) }
print(t.complete("ca", limit: 3))
let c = Counter()
print(c.countDown(from: 10, step: 3), c.total)
print(Tree(items: [3, 1, 4]).pairs(below: 4))

// Generic functions with `where` clauses, protocol compositions, a generic struct with a
// consuming method, and a conditional conformance.
protocol Shape {
    func area() -> Double
}

struct Rect: Shape {
    var w: Double
    var h: Double
    func area() -> Double { w * h }
}

struct Sq: Shape {
    var s: Double
    func area() -> Double { s * s }
}

func totalArea<S: Sequence>(_ shapes: S) -> Double where S.Element: Shape {
    var t = 0.0
    for s in shapes {
        t += s.area()
    }
    return t
}

func commonPrefix<T>(_ a: [T], _ b: [T]) -> [T] where T: Equatable {
    var out: [T] = []
    for i in 0..<min(a.count, b.count) {
        if a[i] != b[i] {
            break
        }
        out.append(a[i])
    }
    return out
}

func countMatching<T: Equatable & Hashable>(_ xs: [T], in set: Set<T>) -> Int {
    xs.filter { set.contains($0) }.count
}

func clamp<T>(_ x: T, _ lo: T, _ hi: T) -> T where T: Comparable {
    min(max(x, lo), hi)
}

struct Pair<A, B> {
    var first: A
    var second: B

    consuming func swapped() -> Pair<B, A> {
        Pair<B, A>(first: second, second: first)
    }
}

extension Pair: Equatable where A: Equatable, B: Equatable {}

print(totalArea([Rect(w: 2, h: 3), Rect(w: 1, h: 0.5)]))
print(totalArea([Sq(s: 3)]))
print(commonPrefix([1, 2, 3, 4], [1, 2, 9]))
print(commonPrefix(Array("swift"), Array("swim")))
print(countMatching(["a", "b", "c", "a"], in: ["a", "c"]))
print(clamp(15, 0, 10), clamp(-3, 0, 10), clamp("m", "a", "k"), clamp(2.5, 1.0, 3.0))
let p = Pair(first: 1, second: "x")
let q = p.swapped()
print(q)
print(q.first, q.second)
print(Pair(first: 1, second: 2) == Pair(first: 1, second: 2), Pair(first: "a", second: 2) == Pair(first: "b", second: 2))

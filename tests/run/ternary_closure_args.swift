// A ternary choosing between two closure literals, passed for a closure parameter: of a
// generic initializer (whose type names the callee's own parameters), a generic function,
// a standard method and a memberwise initializer.
struct Heap<E> {
    let less: (E, E) -> Bool
    var xs: [E]
    init(_ xs: [E], by less: @escaping (E, E) -> Bool) { self.less = less; self.xs = xs.sorted(by: less) }
}
func sorted<T: Comparable>(_ xs: [T], desc: Bool) -> [T] {
    Heap(xs, by: desc ? { $0 > $1 } : { $0 < $1 }).xs
}
func byKey<T>(_ xs: [T], key: @escaping (T) -> Int, reverse: Bool) -> [T] {
    Heap(xs, by: reverse ? { a, b in key(a) > key(b) } : { a, b in key(a) < key(b) }).xs
}
print(sorted([3, 1, 2], desc: true), sorted(["b", "c", "a"], desc: false))
print(byKey(["ccc", "a", "bb"], key: { $0.count }, reverse: true))
let flip = true
let h = Heap([5, 9, 1], by: flip && 1 < 2 ? { $0 > $1 } : { $0 < $1 })
print(h.xs, h.less(1, 2))
struct Rule<T> { let check: (T) -> Bool }
func apply<T>(_ xs: [T], _ f: (T) -> Bool) -> [T] { xs.filter(f) }
func pick<T: Comparable>(_ xs: [T], strict: Bool, limit: T) -> [T] {
    apply(xs, strict ? { $0 < limit } : { $0 <= limit })
}
let up = false
print([3, 1, 2].sorted(by: up ? { $0 < $1 } : { $0 > $1 }))
print(pick([1, 2, 3], strict: true, limit: 2), pick([1, 2, 3], strict: false, limit: 2))
let even = true
let r = Rule<Int>(check: even ? { $0 % 2 == 0 } : { $0 % 2 == 1 })
print([1, 2, 3, 4].filter(r.check))

protocol Event { var name: String { get }; var p: Int { get } }
struct A: Event { let name: String; let p: Int }
func maxBy<T, K: Comparable>(_ xs: [T], _ key: (T) -> K) -> T? {
    var best: T? = nil
    var bestK: K? = nil
    for x in xs { let k = key(x); if bestK == nil || k > bestK! { best = x; bestK = k } }
    return best
}
let events: [any Event] = [A(name: "x", p: 1), A(name: "y", p: 3)]
let top = maxBy(events) { $0.p }
print("top:", top!.name)

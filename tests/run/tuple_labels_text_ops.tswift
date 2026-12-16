// #125: tuple labels through generic results, method results, arrays of labeled tuples
// #137: tuple comparison of non-Copyable fields
// #116: String + / += with an unresolved or generic left side
func minMax<T: Comparable>(_ xs: [T]) -> (min: T, max: T)? {
    guard let f = xs.first else { return nil }
    return (xs.min() ?? copy f, xs.max() ?? f)
}
struct Graph {
    func stats() -> (nodes: Int, edges: Int) { (3, 2) }
    func paths(from s: String) -> (dist: [String: Int], prev: [String: String]) { ([s: 0, "x": 4], [:]) }
}
struct Dist {
    let dist: Int
}
struct Row {
    let team: String
    let name: String
    let points: Int
}
final class Ref<T> {
    var value: T
    init(_ value: T) { self.value = value }
}

func run() {
    let mm = minMax([3, 1, 4])!
    print(mm.min, mm.max, Graph().stats().edges)
    let g = Graph()
    print(g.paths(from: "a").dist["x"]!, g.paths(from: "a").dist.count, Dist(dist: 7).dist)

    let rows: [(name: String, points: Int)] = [("a", 3), ("b", 5)]
    print(rows.map { $0.name }, rows.filter { $0.points > 3 }.count)
    print(rows.sorted { $0.points > $1.points }.map { $0.name })
    for (i, r) in rows.enumerated() {
        print(i, r.name, r.points)
    }

    let table = [Row(team: "b", name: "x", points: 1), Row(team: "a", name: "z", points: 2), Row(team: "a", name: "y", points: 2)]
    print(table.sorted { ($0.team, $0.name) < ($1.team, $1.name) }.map { $0.name })
    print(table.sorted { ($0.team, -$0.points, $0.name) < ($1.team, -$1.points, $1.name) }.map { $0.name })
    let a = table[0]
    let b = table[1]
    print((a.team, a.points) == (b.team, b.points), (a.team, a.name) > (b.team, b.name), a.name)

    let s = Ref("v")
    s.value += "!"
    let w = "hello"
    let cap = w.prefix(1).uppercased() + w.dropFirst().lowercased()
    print(s.value, cap)
}
run()

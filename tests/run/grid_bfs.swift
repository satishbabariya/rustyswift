// Shortest path on a grid: a Hashable value type with operators, a RawRepresentable enum made
// with `Cell.init(rawValue:)`, a BFS over a dictionary of distances
struct Vec2: Hashable, CustomStringConvertible {
    var x: Int, y: Int
    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    static func += (a: inout Vec2, b: Vec2) { a = a + b }
    static let zero = Vec2(x: 0, y: 0)
    var description: String { "(\(x),\(y))" }
    var neighbors: [Vec2] { [Vec2(x: x+1, y: y), Vec2(x: x-1, y: y), Vec2(x: x, y: y+1), Vec2(x: x, y: y-1)] }
}
enum Cell: Character { case wall = "#", open = ".", start = "S", goal = "G" }
struct Grid {
    let cells: [[Cell]]
    init(_ rows: [String]) { cells = rows.map { $0.compactMap(Cell.init(rawValue:)) } }
    subscript(p: Vec2) -> Cell? { cells.indices.contains(p.y) && cells[p.y].indices.contains(p.x) ? cells[p.y][p.x] : nil }
    func find(_ c: Cell) -> Vec2? {
        for (y, row) in cells.enumerated() { if let x = row.firstIndex(of: c) { return Vec2(x: x, y: y) } }
        return nil
    }
    func shortest() -> Int? {
        guard let s = find(.start), let g = find(.goal) else { return nil }
        var dist: [Vec2: Int] = [s: 0]; var q = [s]; var i = 0
        while i < q.count {
            let p = q[i]; i += 1
            if p == g { return dist[p] }
            for n in p.neighbors where self[n] != nil && self[n] != .wall && dist[n] == nil {
                dist[n] = dist[p]! + 1; q.append(n)
            }
        }
        return nil
    }
}
let g = Grid(["S..#....", ".#.#.##.", ".#...#..", ".####.#.", "......#G"])
print(g.shortest().map(String.init) ?? "none", g.find(.goal)!, g[Vec2(x: 3, y: 0)]!.rawValue)
var pos = Vec2.zero; for d in [Vec2(x: 1, y: 0), Vec2(x: 0, y: 2)] { pos += d }; print(pos, Set(pos.neighbors).count)
let counts = g.cells.flatMap { $0 }.reduce(into: [Cell: Int]()) { $0[$1, default: 0] += 1 }
print(counts[.wall]!, counts[.open]!, Cell.allCasesCount)
extension Cell { static var allCasesCount: Int { 4 } }

// Ownership: `origin` is used again after it is put in the set, so it is added as `copy origin` (valid Swift 5.9+).
// Sets of user structs: Hashable synthesis, union/intersection/subtracting, subset tests,
// insert results, removing, and converting to sorted arrays via Comparable.
struct Coord: Hashable, Comparable {
    let x: Int
    let y: Int

    static func < (a: Coord, b: Coord) -> Bool {
        (a.x, a.y) < (b.x, b.y)
    }

    func neighbors() -> Set<Coord> {
        [Coord(x: x + 1, y: y), Coord(x: x - 1, y: y), Coord(x: x, y: y + 1), Coord(x: x, y: y - 1)]
    }
}

let origin = Coord(x: 0, y: 0)
var visited: Set<Coord> = [copy origin]
var frontier = origin.neighbors()
print(frontier.count, frontier.sorted().map { "(\($0.x),\($0.y))" })
for _ in 1...2 {
    var next = Set<Coord>()
    for c in frontier {
        visited.insert(c)
        next.formUnion(c.neighbors())
    }
    frontier = next.subtracting(visited)
}
print(visited.count, frontier.count)
let ring = frontier.filter { abs($0.x) + abs($0.y) == 3 }
print(ring.count == frontier.count, frontier.contains(Coord(x: 3, y: 0)), frontier.contains(origin))
let a: Set<Coord> = [Coord(x: 1, y: 1), Coord(x: 2, y: 2), Coord(x: 3, y: 3)]
let b: Set<Coord> = [Coord(x: 2, y: 2), Coord(x: 4, y: 4)]
print(a.union(b).count, a.intersection(b).sorted(), a.symmetricDifference(b).count)
print(a.isSubset(of: visited), Set([Coord(x: 1, y: 0)]).isSubset(of: visited), a.isDisjoint(with: [Coord(x: 9, y: 9)]))
var s = a
let removed = s.remove(Coord(x: 1, y: 1))
let missing = s.remove(Coord(x: 7, y: 7))
print(removed!, missing == nil, s.count, s.min()!, s.max()!)
let (inserted, member) = s.insert(Coord(x: 2, y: 2))
print(inserted, member.x)

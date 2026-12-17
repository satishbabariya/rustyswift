// Element closures that only read their element are lent each element (no copy); closures
// whose element escapes keep the copy. The results and side effects are the same either way.
struct Rec {
    var name: String
    var group: Int
    var score: Double
    var tags: [Int]
}
let rs = [Rec(name: "ann", group: 1, score: 91.5, tags: [1, 2]), Rec(name: "bob", group: 2, score: 40, tags: []),
          Rec(name: "cy", group: 1, score: 95, tags: [3])]

// only read: lent
let best = rs.filter { $0.score > 90 }.map { $0.group }
let total = rs.reduce(0) { $0 + $1.group * 2 }
let any = rs.contains { $0.name == "bob" }
let all = rs.allSatisfy { r in r.name.count >= 2 && !r.tags.contains(9) }
let first = rs.first { $0.name.hasPrefix("c") }
let n = rs.count { $0.tags.isEmpty }
let labels = rs.map { "\($0.name):\($0.score)" }
let shout = rs.map { $0.name.uppercased() }
print(best, total, any, all, first?.name ?? "-", n, labels, shout)

// a field escapes: copied once; the element itself escapes: copied
let names = rs.map { $0.name }
let tags = rs.map { $0.tags }
let copies = rs.map { copy $0 }
let same = rs.map { $0 }
print(names, tags, copies.map { $0.name }, same.count)

// mixed and not provable: owned form
let tagsOf = rs.compactMap { $0.tags.isEmpty ? nil : $0.tags }
let nested = rs.map { r in [10, 20].map { r.group + $0 } }
let joined = rs.map { $0.name + "!" }
let byGroup: (Rec) -> Int = { $0.group }
let groups = rs.map(byGroup)
func keys<T>(_ xs: [T], _ f: (T) -> String) -> [String] { xs.map { f($0) } }
print(tagsOf, nested, joined, groups, keys(copy rs) { $0.name })

// effects on captured state keep their order and count
var log: [String] = []
let kept = rs.filter { log.append($0.name); return $0.group == 1 }
var seen = 0
rs.forEach { seen += $0.group }
var calls = 0
func tick(_ g: Int) -> Int { calls += 1; return g * 10 }
let ticks = rs.map { tick($0.group) }
print(kept.map { $0.name }, log, seen, ticks, calls)

// elements of other value types
let words = ["kiwi", "fig", "banana"]
let grid = [[1, 2], [3], []]
print(words.filter { $0.count > 3 }, words.map { $0.count }, grid.filter { !$0.isEmpty }.map { $0.count },
      words.first { $0 > "f" } ?? "-", grid.reduce(0) { $0 + $1.count })
// the original array is untouched
print(rs.map { $0.name }, rs[0].tags)

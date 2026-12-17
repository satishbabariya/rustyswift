// Sorting arrays of tuples with multi-key comparators, tuple comparison operators,
// destructuring in closures and loops, min/max(by:) on tuples.
let scores: [(name: String, team: String, points: Int)] = [
    ("ann", "red", 12), ("bob", "blue", 15), ("cy", "red", 15),
    ("dee", "blue", 9), ("eli", "red", 12), ("fay", "green", 15),
]
let ranked = scores.sorted { a, b in
    if a.points != b.points {
        return a.points > b.points
    }
    return a.name < b.name
}
for (i, s) in ranked.enumerated() {
    print(i + 1, s.name, s.team, s.points)
}
let byTeamThenPoints = scores.sorted { ($0.team, -$0.points, $0.name) < ($1.team, -$1.points, $1.name) }
print(byTeamThenPoints.map { "\($0.team):\($0.name)" })
let best = scores.max { $0.points < $1.points || ($0.points == $1.points && $0.name > $1.name) }!
let worst = scores.min { $0.points < $1.points }!
print(best.name, worst.name)
print((1, "b") < (1, "c"), (2, "a") > (1, "z"), (3, 4) == (3, 4), (1, 2, 3) <= (1, 2, 3))
let pairs = [(3, "c"), (1, "a"), (2, "b"), (1, "z")]
print(pairs.sorted { $0 < $1 }.map { $0.1 })
let (evens, odds) = (1...10).reduce(into: ([Int](), [Int]())) { acc, n in
    if n % 2 == 0 {
        acc.0.append(n)
    } else {
        acc.1.append(n)
    }
}
print(evens, odds)
var totals: [(String, Int)] = []
for (name, team, points) in scores {
    if let i = totals.firstIndex(where: { $0.0 == team }) {
        totals[i].1 += points
    } else {
        totals.append((team, points))
    }
    _ = name
}
print(totals)

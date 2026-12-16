// Sorting: a stable sort by one key keeps the earlier order of equal elements, multi-key
// comparators with tuples, descending order, sort(by:) in place, and min/max(by:) ties.
struct Player {
    let name: String
    let team: String
    let score: Int
}

let players = [
    Player(name: "Ann", team: "red", score: 30),
    Player(name: "Bob", team: "blue", score: 25),
    Player(name: "Cid", team: "red", score: 25),
    Player(name: "Dee", team: "blue", score: 30),
    Player(name: "Eve", team: "green", score: 25),
]
let byScore = players.sorted { $0.score > $1.score }
print(byScore.map { $0.name })
let byTeam = byScore.sorted { $0.team < $1.team }
print(byTeam.map { "\($0.team):\($0.name)" })
let multi = players.sorted { ($0.team, $1.score, $0.name) < ($1.team, $0.score, $1.name) }
print(multi.map { $0.name })
var nums = [5, -3, 2, -8, 7, 0]
nums.sort { abs($0) < abs($1) }
print(nums)
let words = ["kiwi", "fig", "banana", "date", "apple"]
print(words.sorted { $0.count != $1.count ? $0.count < $1.count : $0 < $1 })
print(words.sorted(by: >))
print(players.min { $0.score < $1.score }!.name, players.max { $0.score < $1.score }!.name)

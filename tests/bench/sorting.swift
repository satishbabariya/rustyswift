// sorting with closures: an array of structs sorted by several keys, plus map/filter/reduce
// pipelines over the result.
struct Record {
    var name: String
    var group: Int
    var score: Double
    var id: Int
}

var seed = 3
func next() -> Int {
    seed = (seed &* 1103515245 &+ 12345) & 0x7fffffff
    return seed >> 8
}

let syllables = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"]
var records: [Record] = []
for i in 0..<300_000 {
    var name = ""
    for _ in 0..<3 {
        name += syllables[next() % syllables.count]
    }
    records.append(Record(name: name, group: next() % 50, score: Double(next() % 10_000) / 100, id: i))
}

var checksum = 0
for round in 0..<4 {
    let sorted = records.sorted { a, b in
        if a.group != b.group { return a.group < b.group }
        if a.score != b.score { return a.score > b.score }
        if a.name != b.name { return a.name < b.name }
        return a.id < b.id
    }
    let best = sorted.filter { $0.score > 90 }.map { $0.id }
    let total = sorted.reduce(0) { $0 + $1.id % (round + 7) }
    checksum = checksum &+ best.count &+ total &+ sorted[round * 1000].id
}
var byId = copy records
byId.sort { $0.id > $1.id }
let names = records.map { $0.name }.sorted()
print("checksum: \(checksum)")
print("first: \(names[0]), last: \(names[names.count - 1]), top id: \(byId[0].id)")

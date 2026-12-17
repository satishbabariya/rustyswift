// #256: comparing an optional with a named value only reads the value.
let best: String? = "b"
let name = "b"
print(best == name, name == best, best != name)
print(name)

// #258: a dictionary's keys and values are arrays, so closures over them are typed.
struct Room {
    let visits: Int
    let items: [Int]
}
let rooms: [String: Room] = ["a": Room(visits: 0, items: [1, 2]), "b": Room(visits: 2, items: [3])]
print(rooms.values.filter { $0.visits > 0 }.count)
print(rooms.values.map { r in r.items.reduce(0, +) }.sorted())
print(rooms.keys.filter { $0 != "a" })

// #261: split with all three arguments on a String.
let line = "name (3) *: a b"
let halves = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
print(halves)
print("a::b".split(separator: ":", maxSplits: 5, omittingEmptySubsequences: false))

// #262: the pieces of a split are Strings, so `last == "*"` lifts the literal.
let head = halves[0].split(separator: " ").map { String($0) }
print(head.last == "*", head.first == "name", "x,y".split(separator: ",", omittingEmptySubsequences: false).last == "y")

// #263: a literal ternary branch takes the other branch's numeric type.
func width(_ lo: Double, _ hi: Double, _ buckets: Int) -> Double {
    let w = hi == lo ? 1 : (hi - lo) / Double(buckets)
    return w
}
print(width(0, 10, 4), width(3, 3, 4))
let xs: [Double] = [2, 4]
let sd = xs.count < 2 ? 0 : (xs[1] - xs[0]).squareRoot()
print(sd)

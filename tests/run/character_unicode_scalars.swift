// A Character's `unicodeScalars` (its count, its values) in a program that also declares a
// type with a stored `count` property.
struct Frequency {
    let word: String
    let count: Int
}
let s = "aé👍🏽🇯🇵"
print(s.map { $0.unicodeScalars.count })
let f = Frequency(word: "x", count: 3)
let c: Character = "👍🏽"
print(f.count, c.unicodeScalars.count, c.unicodeScalars.map { $0.value }, c.unicodeScalars.first!.value)
print(s.filter { $0.unicodeScalars.count > 1 }.count)

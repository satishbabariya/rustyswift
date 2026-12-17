// Character is ::rustyswift_rt::Character: double-quoted literals typed from context,
// `for c in s` yields Characters, comparisons are canonical for text (issue #15).
enum Status: Character { case on = "1", off = "0" }
func grade(_ ok: Bool) -> Character { ok ? "A" : "F" }
func kind(_ c: Character) -> String {
    switch c {
    case "a", "e": return "vowel"
    case "0"..."9": return "digit"
    case "🇨🇭": return "flag"
    default: return "other"
    }
}
let c: Character = "x"
let flag: Character = "🇨🇭"
let isA = "abc".map { $0 == "a" }
let table: [Character: Int] = ["I": 1, "V": 5]
print(c, flag, grade(true), grade(false), isA, table["V"]!, Status.on.rawValue)
print(Status(rawValue: "0") == .off, Status(rawValue: "2") == nil)
var letters = 0
for ch in "hé 🇨🇭!" {
    if ch.isLetter { letters += 1 }
    print(kind(ch), terminator: " ")
}
print(letters)
for ch in "ab".reversed() { print(ch, terminator: "") }
print()
print(Array("hi"), String(["o", "k"].compactMap { $0.first }))
let cs: [Character] = ["n", "f", "c"]
print(String(cs), String(42))
print("caf\u{E9}" == "cafe\u{301}", "a" < "b", "b" <= "a", 3 != 4)
let e1: Character = "\u{E9}"
let e2: Character = "e\u{301}"
print(e1 == e2, Set([e1, e2]).count)

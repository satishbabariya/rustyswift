// Unicode-heavy text: grapheme clusters vs scalars vs UTF-8, combining marks, emoji sequences,
// canonical equivalence, case mapping of non-ASCII letters.
let words = ["café", "cafe\u{301}", "naïve", "🇯🇵", "👨‍👩‍👧", "ﬁ", "Straße", "한국어"]
for w in words {
    print(w, w.count, w.unicodeScalars.count, w.utf8.count)
}
print("café" == "cafe\u{301}", "café".utf8.count == "cafe\u{301}".utf8.count)
print("Straße".uppercased(), "ÉCOLE".lowercased(), "ǅ".lowercased())
let flags = "🇫🇷🇩🇪🇮🇹"
print(flags.count, Array(flags).map { String($0) }.joined(separator: "|"))
let mixed = "a😀b👍🏽c"
print(mixed.count, mixed.reversed().map { String($0) }.joined())
var counts: [Character: Int] = [:]
for ch in "mañana ñu" {
    counts[ch, default: 0] += 1
}
print(counts["ñ"]!, counts["a"]!, counts[" "]!, counts["n"]!)
let e1: Character = "é"
let e2: Character = "e\u{301}"
print(e1 == e2, String(e1).unicodeScalars.count, String(e2).unicodeScalars.count)
print("über".hasPrefix("u"), "über".hasPrefix("ü"), "Zoë".contains("ë"))

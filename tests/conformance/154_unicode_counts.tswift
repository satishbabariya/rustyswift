// Unicode: Character counts versus unicode scalar and UTF-8 counts, grapheme clusters
// (combining marks, flags, ZWJ sequences), canonical equivalence in ==, and case mapping.
let cafe1 = "caf\u{E9}"
let cafe2 = "cafe\u{301}"
print(cafe1.count, cafe2.count, cafe1 == cafe2)
print(cafe1.unicodeScalars.count, cafe2.unicodeScalars.count)
print(cafe1.utf8.count, cafe2.utf8.count)
let flag = "\u{1F1EF}\u{1F1F5}"
print(flag.count, flag.unicodeScalars.count, flag.utf8.count)
let mixed = "a" + flag + "b"
print(String(mixed.reversed()) == "b" + flag + "a", mixed.count)
let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"
print(family.count, family.unicodeScalars.count)
for c in "h\u{E9}llo" where !c.isASCII {
    print("non-ASCII:", c)
}
let scalars = "ABC".unicodeScalars.map { $0.value }
print(scalars)
print("\u{DC}N\u{EF}C\u{F6}D\u{C9}".lowercased(), "stra\u{DF}e".uppercased())

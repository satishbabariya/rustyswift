// Strings count extended grapheme clusters; scalars and UTF-8 are separate views.
let cafe = "caf\u{E9}"
print(cafe.count)
print(cafe.unicodeScalars.count)
print(cafe.utf8.count)
let decomposed = "cafe\u{301}"
print(decomposed.count)
print(decomposed.unicodeScalars.count)
print(cafe == decomposed)
let thumbs = "\u{1F44D}\u{1F3FD}"
print(thumbs.count, thumbs.unicodeScalars.count, thumbs.utf8.count)
let flag = "\u{1F1E8}\u{1F1ED}"
print(flag.count)
let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"
print(family.count, family.unicodeScalars.count)
let mixed = "a\u{E9}\u{1F44D}\u{1F3FD}"
for c in mixed {
    print(c, terminator: "|")
}
print()
print(Array("h\u{E9}llo"))
print("h\u{E9}llo".reversed().count)
print(String("a\u{F1}b".reversed()))

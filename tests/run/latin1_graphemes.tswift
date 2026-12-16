// Character segmentation of Latin-1 text, the fast path, next to combining marks, CR LF and
// non-Latin scalars, which take the full rules.
let words = ["naïve", "Straße", "cafe\u{301}", "u\u{308}ber", "a\r\nb", "ñ\u{303}", "×÷", "é🇫🇷", "ß\u{200D}x"]
for w in words {
    let letters = w.filter { $0.isLetter }
    print(w.count, letters.count, w.unicodeScalars.count)
}
var chars: [Character] = []
for c in "Größe\u{301}!\r\n" {
    chars.append(c)
}
print(chars.count, chars[3] == "ß", chars[4] == "e\u{301}", chars[6] == "\r\n")
print("ÀÉÎõü".lowercased(), "àéîõü".uppercased())

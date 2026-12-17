// Character properties: isLetter, isNumber, wholeNumberValue, isUppercase, isWhitespace,
// isPunctuation, asciiValue, hexDigitValue, case conversion of characters.
let sample = "Aé9 ½,ß\tZ!٣"
for ch in sample {
    var tags: [String] = []
    if ch.isLetter { tags.append("letter") }
    if ch.isNumber { tags.append("number") }
    if ch.isUppercase { tags.append("upper") }
    if ch.isLowercase { tags.append("lower") }
    if ch.isWhitespace { tags.append("space") }
    if ch.isPunctuation { tags.append("punct") }
    if ch.isASCII { tags.append("ascii") }
    let shown = ch.isWhitespace ? "ws" : String(ch)
    print(shown, tags.joined(separator: ","), ch.wholeNumberValue ?? -1)
}
print(Character("a").asciiValue!, Character("é").asciiValue == nil)
print(Character("F").hexDigitValue!, Character("g").hexDigitValue == nil, Character("7").hexDigitValue!)
print(Character("q").uppercased(), Character("ß").uppercased(), Character("Σ").lowercased())
let digits = "a1b22c333".filter { $0.isNumber }
print(digits, digits.compactMap { $0.wholeNumberValue }.reduce(0, +))
let letters = "Hello World".filter { $0.isLetter }
print(letters, letters.filter { $0.isUppercase }.count)
var shifted = ""
for ch in "abz" {
    let v = ch.asciiValue! - 97
    shifted.append(Character(UnicodeScalar((v + 1) % 26 + 97)))
}
print(shifted)

// String processing: sentence and word statistics over a paragraph using split with
// closures, Character properties, prefix/suffix checks, a caesar cipher over ASCII letters
// via unicodeScalars, and capitalisation of each word.
let text = "The quick brown fox. It jumps over 2 lazy dogs! Does it? Yes, it does."

let sentences = text.split { $0 == "." || $0 == "!" || $0 == "?" }
    .map { s in String(s.drop(while: { $0 == " " })) }
    .filter { !$0.isEmpty }
print(sentences.count, sentences.last!)

let words = text.split { !$0.isLetter && !$0.isNumber }.map { String($0) }
print(words.count, words.filter { $0.first!.isUppercase }.count, words.filter { w in w.allSatisfy { $0.isNumber } })
let longest = words.reduce("") { $1.count > $0.count ? $1 : $0 }
print(longest, words.filter { $0.hasPrefix("d") || $0.hasSuffix("s") }.joined(separator: ","))

var lengths: [Int: Int] = [:]
for w in copy words {
    lengths[w.count, default: 0] += 1
}
print(lengths.keys.sorted().map { "\($0):\(lengths[$0]!)" }.joined(separator: " "))

func caesar(_ s: String, _ shift: Int) -> String {
    var out = ""
    for u in s.unicodeScalars {
        let v = Int(u.value)
        if v >= 65 && v <= 90 {
            out.append(Character(Unicode.Scalar(UInt8((v - 65 + shift + 26) % 26 + 65))))
        } else if v >= 97 && v <= 122 {
            out.append(Character(Unicode.Scalar(UInt8((v - 97 + shift + 26) % 26 + 97))))
        } else {
            out.append(Character(u))
        }
    }
    return out
}

let secret = caesar("Hello, World! xyz", 3)
print(secret, caesar(secret, -3))

func titleCase(_ s: String) -> String {
    s.split(separator: " ").map { w in w.prefix(1).uppercased() + w.dropFirst().lowercased() }
        .joined(separator: " ")
}
print(titleCase("the RUST and swift book"))
print(text.filter { $0.isPunctuation }.count, text.lowercased().filter { "aeiou".contains($0) }.count)

let passage = """
It was the best of times, it was the worst of times, it was the age of wisdom, \
it was the age of foolishness, it was the epoch of belief, it was the epoch of incredulity. \
The dogs' bowls were empty; the cat's weren't. Times change -- times DO change!
"""

print("== words")
let ws = words(in: passage)
print("count:", ws.count, "distinct:", Set(ws).count)
print("first 8:", ws.prefix(8).joined(separator: " "))
print("longest:", ws.max { a, b in a.count != b.count ? a.count < b.count : a > b } ?? "-")
let apostrophes = ws.filter { $0.contains("'") }
print("with apostrophes:", apostrophes)

print("== frequency")
let stop: Set<String> = ["the", "of", "it", "was"]
for (i, f) in topWords(ws, limit: 8, ignoring: stop).enumerated() {
    let bar = String(repeating: "#", count: f.count)
    print("\(i + 1).", fit(f.word, 12), String(f.count).count == 1 ? " \(f.count)" : "\(f.count)", bar)
}
let byLength = Dictionary(grouping: Set(ws), by: { $0.count })
for len in byLength.keys.sorted().suffix(3) {
    print("length \(len):", byLength[len]!.sorted().joined(separator: ", "))
}

print("== characters")
let sample = "Café naïve 👍🏽 São Paulo 🇯🇵!"
print("characters:", sample.count, "scalars:", sample.unicodeScalars.count, "utf8:", sample.utf8.count)
print("letters:", sample.filter { $0.isLetter }.count, "uppercase:", sample.filter { $0.isUppercase }.map { String($0) }.joined())
let nonASCII = sample.filter { !$0.isASCII }
print("non-ascii:", String(nonASCII), nonASCII.map { "\($0.unicodeScalars.count)" }.joined(separator: ","))
let scalarHex = "é👍".unicodeScalars.map { "U+" + String($0.value, radix: 16, uppercase: true) }
print("scalars of é👍:", scalarHex.joined(separator: " "))
print("reversed:", String(sample.reversed()))

print("== substrings")
let line = "name=Ada Lovelace; born=1815;  field=mathematics; bad; note=a=b"
for (k, v) in parsePairs(line) {
    print("  \(k) -> \(v)")
}
let path = "/usr/local/share/doc/readme.txt"
let parts = path.split(separator: "/")
print(parts.count, parts.last!, parts.dropLast().joined(separator: "|"))
if let dot = path.lastIndex(of: ".") {
    let stem = path[path.index(after: path.lastIndex(of: "/")!)..<dot]
    print("stem:", stem, "ext:", path[path.index(after: dot)...])
}
let csv = "a,,b,c,"
print(csv.split(separator: ",").count, csv.split(separator: ",", omittingEmptySubsequences: false).count)
print(csv.split(separator: ",", maxSplits: 1).map { "[\($0)]" }.joined())
let sentence = "  padded   with   spaces  "
let trimmed = sentence.drop(while: { $0 == " " }).reversed().drop(while: { $0 == " " }).reversed()
print("[\(String(trimmed))]", sentence.split(separator: " ").joined(separator: "_"))

print("== transforms")
for s in ["A man, a plan, a canal: Panama", "Not a palindrome", "Was it a car or a cat I saw?"] {
    print(isPalindrome(s) ? "yes" : "no ", s)
}
let secret = caesar("Hello, World! xyz", by: 3)
print(secret, "->", caesar(secret, by: -3))
print(runLength("aaabccddddde"), runLength(""), runLength("👍👍x"))
print(acronym("portable network graphics"), acronym("read-eval-print loop"))
print(words(in: "Hello, hello HELLO! 42 times").map { $0.capitalized() }.joined(separator: " "))

print("== wrap")
for (i, l) in wrap(passage, width: 36).enumerated() {
    print(String(i + 1).count == 1 ? " \(i + 1)" : "\(i + 1)", "|" + fit(l, 36) + "|")
}

extension String {
    func capitalized() -> String {
        guard let f = first else { return self }
        return f.uppercased() + dropFirst().lowercased()
    }
}

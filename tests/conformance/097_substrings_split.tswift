// Substrings and splitting: split with omittingEmptySubsequences and maxSplits, split by a
// closure, components joined back, prefix/suffix/dropFirst on strings, Substring to String.
let csv = "name,age,,city,"
print(csv.split(separator: ","))
print(csv.split(separator: ",", omittingEmptySubsequences: false))
print(csv.split(separator: ",", maxSplits: 1))
let sentence = "  the quick  brown\tfox  "
let words = sentence.split(whereSeparator: { $0 == " " || $0 == "\t" })
print(words.count, words.map { String($0) })
print(words.map { $0.count }, words.joined(separator: "_"))
let line = "key=value=more"
if let eq = line.firstIndex(of: "=") {
    let key = line[..<eq]
    let value = line[line.index(after: eq)...]
    print(key, value, key.count + value.count)
}
let path = "/usr/local/bin/swift"
let parts = path.split(separator: "/")
print(parts.last!, parts.dropLast().joined(separator: "/"), parts.count)
let word = "substring"
print(word.prefix(3), word.suffix(4), word.dropFirst(3), word.dropLast(6))
print(word.prefix(while: { $0 != "t" }), word.drop(while: { $0 != "t" }))
let sub = word.dropFirst(3).prefix(3)
let owned = String(sub)
print(sub, owned.uppercased(), owned.count)
let lines = "a\nbb\n\nccc".split(separator: "\n", omittingEmptySubsequences: false)
print(lines.map { $0.count })
let joined = ["x", "y", "z"].joined()
print(joined, ["one"].joined(separator: ", "), [String]().joined(separator: "-").isEmpty)

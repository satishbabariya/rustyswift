// String indices: index(_:offsetBy:) and its limitedBy: form, distance(from:to:),
// firstIndex/lastIndex(of:), insert/remove at an index, replacing and removing subranges,
// and a palindrome check by index arithmetic.
var s = "Hello, World"
let i = s.index(s.startIndex, offsetBy: 7)
print(s[i], s[s.index(before: s.endIndex)])
print(s.distance(from: s.startIndex, to: i))
if let comma = s.firstIndex(of: ",") {
    print(String(s[..<comma]), String(s[s.index(comma, offsetBy: 2)...]))
}
print(s.index(s.startIndex, offsetBy: 50, limitedBy: s.endIndex) == nil)
if let lastO = s.lastIndex(of: "o") {
    print(s.distance(from: s.startIndex, to: lastO))
}
s.insert("!", at: s.endIndex)
s.remove(at: s.startIndex)
print(s)
if let r = s.firstRange(of: "World") {
    s.replaceSubrange(r, with: "Swift")
}
print(s, s.count)
s.removeSubrange(s.startIndex..<s.index(s.startIndex, offsetBy: 5))
print("[\(s)]")
let word = "racecar"
var ok = true
for k in 0..<word.count / 2 {
    let a = word[word.index(word.startIndex, offsetBy: k)]
    let b = word[word.index(word.endIndex, offsetBy: -1 - k)]
    if a != b {
        ok = false
    }
}
print(ok)

// String.Index APIs: startIndex/endIndex, index(after:), index(_:offsetBy:), limitedBy,
// firstIndex(of:), ranges of indices, distance, and slicing with them.
let s = "Hello, wörld! 👋🏼 bye"
let start = s.startIndex
print(s[start], s[s.index(after: start)], s[s.index(start, offsetBy: 7)])
let comma = s.firstIndex(of: ",")!
print(s[..<comma], "|", s[s.index(after: comma)...])
print(s.distance(from: start, to: comma))
let wave = s.firstIndex(of: "👋🏼")!
print(s.distance(from: start, to: wave), s[wave])
let last = s.index(before: s.endIndex)
print(s[last], s.distance(from: wave, to: s.endIndex))
if let far = s.index(start, offsetBy: 100, limitedBy: s.endIndex) {
    print("far", s[far])
} else {
    print("offset 100 is out of bounds")
}
let mid = s.index(start, offsetBy: 7, limitedBy: s.endIndex)!
print(s[mid...].prefix(5))
var i = s.startIndex
var caps = ""
while i < s.endIndex {
    if s[i].isUppercase {
        caps.append(s[i])
    }
    i = s.index(after: i)
}
print(caps)
if let r = s.firstRange(of: "wörld") {
    print(s[r], s.distance(from: s.startIndex, to: r.lowerBound), s.distance(from: r.lowerBound, to: r.upperBound))
}
let lastSpace = s.lastIndex(of: " ")!
print(s[s.index(after: lastSpace)...])
var t = "abcdef"
t.insert("X", at: t.index(t.startIndex, offsetBy: 3))
t.remove(at: t.startIndex)
print(t, t.count)
let idx = t.firstIndex(where: { $0 == "X" })!
t.replaceSubrange(idx...idx, with: "--")
print(t)

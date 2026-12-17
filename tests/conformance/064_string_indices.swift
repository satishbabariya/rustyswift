// String indices, substrings and in-place string mutation.
let s = "Hello, Swift"
let comma = s.firstIndex(of: ",")!
print(s[..<comma])
print(s[s.index(after: comma)...])
let start = s.index(s.startIndex, offsetBy: 7)
print(s[start...])
print(s.prefix(5), s.suffix(5))
print(s.dropLast(7))
print(Array(s.utf8.prefix(3)))
print(s.firstIndex(of: "z") == nil)
print(s.distance(from: s.startIndex, to: s.lastIndex(of: "l")!))
var t = copy s
t.removeFirst()
t.removeLast(2)
print(t)
t.insert("!", at: t.startIndex)
print(t)
print(s.lowercased().filter { "aeiou".contains($0) })

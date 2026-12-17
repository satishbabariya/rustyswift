// #134: firstRange(of:), replacing(_:with:), replaceSubrange(_:with:), String(decoding:as:),
// Unicode.Scalar as an expression and a literal type, standard subscripts not consuming the index
var s = "Hello, wörld 👋🏼"
if let r = s.firstRange(of: "wörld") {
    print(s[r], r.lowerBound, r.upperBound, s.distance(from: r.lowerBound, to: r.upperBound))
}
print(s.firstRange(of: "xyz") == nil)
print(s.replacing("l", with: "L"), "aaaa".replacing("a", with: "b", maxReplacements: 3))
let comma = s.firstIndex(of: ",")!
s.replaceSubrange(comma...comma, with: ";")
s.replaceSubrange(s.index(before: s.endIndex)..<s.endIndex, with: "!")
print(s)
var t = "a-b-c"
t.replace("-", with: " + ")
print(t)
print(String(decoding: [104, 105], as: UTF8.self), String(decoding: [0xE2, 0x9C, 0x93] as [UInt8], as: UTF8.self))
let sc: Unicode.Scalar = "A"
print(sc.value)
if let smile = Unicode.Scalar(0x1F600 as UInt32) {
    print(smile, smile.value)
}
print(Unicode.Scalar(UInt32(0xD800)) == nil)
let d = ["k": 1]
let key = "k"
print(d[key]!, key)

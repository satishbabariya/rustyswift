// `String.UnicodeScalarView` as a value: built empty, from scalars, appended to and turned back into
// a String; `Unicode.Scalar(72)` of a literal (a `UInt8`, so not failable); scalar values.
var out: [Unicode.Scalar] = []
out.append(Unicode.Scalar(72))
out.append("é")
let s = String(String.UnicodeScalarView(out))
print(s, out.count)
func caesar(_ s: String, by k: UInt32) -> String {
    var view = String.UnicodeScalarView()
    for u in s.unicodeScalars {
        let shifted = u.value >= 97 && u.value <= 122 ? (u.value - 97 + k) % 26 + 97 : u.value
        view.append(Unicode.Scalar(shifted)!)
    }
    return String(view)
}
print(caesar("hello, world", by: 3))
var v2: String.UnicodeScalarView = "abc".unicodeScalars
v2.append(contentsOf: "dé".unicodeScalars)
print(v2.count, String(v2), v2.map { $0.value }.reduce(0, +))
let u: Unicode.Scalar = "a"
let x = u.value
print(x + 1, ["a".unicodeScalars.first!].map { $0.value }.reduce(0, +))

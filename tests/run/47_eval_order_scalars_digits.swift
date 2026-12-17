// `a[i()] += v()` evaluates the index first (#105); `s.unicodeScalars.append` mutates `s`
// (#106); `wholeNumberValue` of non-ASCII digits (#107).
func index(_ i: Int) -> Int {
    print("index \(i)")
    return i
}
func value(_ v: Int) -> Int {
    print("value \(v)")
    return v
}
var a = [0, 0, 0]
a[index(0)] += value(1)
a[index(2)] -= value(5)
a[index(1)] *= value(3)
var k = 1
a[k] += a[0] + 10
print(a)

var built = "H"
for v: UInt32 in [0x00EF, 0x2603] {
    if let sc = UnicodeScalar(v) {
        built.unicodeScalars.append(sc)
    }
}
print(built, built.count)
let more = "!?"
built.unicodeScalars.append(contentsOf: more.unicodeScalars)
print(built, built.unicodeScalars.count, more)

let digits: [Character] = ["7", "٣", "५", "x", "½", "④"]
print(digits.map { $0.wholeNumberValue ?? -1 })
print(Character("٣").isNumber, Character("٣").wholeNumberValue != nil)

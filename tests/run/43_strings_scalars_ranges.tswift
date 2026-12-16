// Unicode scalars, String indices, debugPrint, printing ranges and Result.
let u: UnicodeScalar = UnicodeScalar(UInt8(97))
print(u, u.value, Character(u))
let big: UInt32 = 0x1F600
if let e = UnicodeScalar(big) { print(e) }
print(UnicodeScalar(UInt32(0xD800)) == nil)
for sc in "hé".unicodeScalars { print(sc.value) }

let s = "Hello, Swift"
let i: String.Index = s.index(s.startIndex, offsetBy: 4)
print(s[i], s[s.startIndex..<i], s[...i])
print(s.distance(from: s.startIndex, to: s.endIndex))
print(s.index(s.startIndex, offsetBy: 20, limitedBy: s.endIndex) == nil)
var t = copy s
let r = t.remove(at: t.index(before: t.endIndex))
t.insert(contentsOf: ">> ", at: t.startIndex)
print(r, t)
t.removeFirst(3)
print(t)

debugPrint("a\tb", 1, [1, 2], Optional("x"))
debugPrint(Character("c"), separator: "|")
print(0..<3, 1...5, [0..<2])
let half = 2...
print(half)
print(..<4)
enum E: Error { case bad }
let ok: Result<Int, E> = .success(3)
let no: Result<Int, E> = .failure(.bad)
print(ok, no)
print([ok])

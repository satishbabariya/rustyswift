// Unicode scalar and UTF-8 views: scalar values, building strings from scalars, UTF-8 byte
// counts and bytes, a simple scalar-level transliteration and a byte checksum.
let s = "Añ€😀"
print(s.unicodeScalars.map { $0.value })
print(s.utf8.map { $0 })
print(s.utf8.count, s.unicodeScalars.count, s.count)
var built = ""
for v: UInt32 in [72, 0x00EF, 0x2603, 0x1F600] {
    if let sc = Unicode.Scalar(v) {
        built.unicodeScalars.append(sc)
    }
}
print(built, built.count)
print(Unicode.Scalar(UInt32(0xD800)) == nil)
let accents = "Crème Brûlée à la Façon"
var plain = ""
for sc in accents.unicodeScalars {
    switch sc.value {
    case 0xE0...0xE5: plain += "a"
    case 0xE7: plain += "c"
    case 0xE8...0xEB: plain += "e"
    case 0xEE, 0xEF: plain += "i"
    case 0xF9...0xFC: plain += "u"
    default: plain.unicodeScalars.append(sc)
    }
}
print(plain)
var sum = 0
for b in "checksum ✓".utf8 {
    sum = (sum * 31 + Int(b)) % 1_000_007
}
print(sum)
let ascii = "Hi!".unicodeScalars.filter { $0.isASCII }.map { String($0.value, radix: 16) }
print(ascii)
print(String(decoding: [0x48, 0x69, 0xE2, 0x9C, 0x93] as [UInt8], as: UTF8.self))

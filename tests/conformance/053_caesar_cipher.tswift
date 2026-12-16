// Caesar cipher over ASCII letters.
func shift(_ c: Character, by k: Int) -> Character {
    guard let a = c.asciiValue, c.isLetter else { return c }
    let base: UInt8 = c.isUppercase ? 65 : 97
    let off = (Int(a - base) + k % 26 + 26) % 26
    return Character(UnicodeScalar(base + UInt8(off)))
}

func caesar(_ s: String, _ k: Int) -> String {
    String(s.map { shift($0, by: k) })
}

let msg = "Hello, World!"
let enc = caesar(msg, 3)
print(enc)
print(caesar(enc, -3))
print(caesar("xyz ABC", 4))
func rot13(_ s: String) -> String { caesar(s, 13) }
print(rot13(rot13("Swift & Rust")))
print((0..<26).map { k in caesar("abc", k) }.filter { $0.hasPrefix("a") || $0.hasPrefix("z") })

// Bit manipulation: an OptionSet of permissions with set algebra and raw values, population and
// trailing-zero counts, shifts and masks, String(_:radix:) padded with zeros, Int(_:radix:).
struct Permissions: OptionSet {
    let rawValue: Int
    static let read = Permissions(rawValue: 1 << 0)
    static let write = Permissions(rawValue: 1 << 1)
    static let execute = Permissions(rawValue: 1 << 2)
    static let all: Permissions = [.read, .write, .execute]
}

func binary(_ n: Int, width: Int) -> String {
    let s = String(n, radix: 2)
    return String(repeating: "0", count: max(0, width - s.count)) + s
}

var p: Permissions = [.read]
p.insert(.write)
print(p.rawValue, p.contains(.write), p.contains(.execute))
p.remove(.read)
print(p.rawValue, Permissions.all.rawValue, Permissions.all.subtracting(p).rawValue)
let x = 0b1011_0110
print(binary(x, width: 8), x.nonzeroBitCount, x.trailingZeroBitCount)
print(binary(x >> 2, width: 8), binary((x << 1) & 0xFF, width: 8), binary(x ^ 0xFF, width: 8))
print(String(255, radix: 16), String(255, radix: 16, uppercase: true), Int("ff", radix: 16)!, Int("102", radix: 2) == nil)
var mask: UInt8 = 0
for bit in [0, 3, 7] {
    mask |= 1 << bit
}
print(mask, ~mask)

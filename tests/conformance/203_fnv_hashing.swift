// Integer arithmetic: FNV-1a 64-bit hashing of UTF-8 bytes using wrapping multiply (&*),
// a linear congruential generator with &+ and &*, bit masking, and UInt8 wrap-around.
// Ownership: the hash takes a `borrowing String` (valid Swift 5.9+).
func fnv1a(_ s: borrowing String) -> UInt64 {
    var h: UInt64 = 0xcbf29ce484222325
    for b in s.utf8 {
        h ^= UInt64(b)
        h = h &* 0x100000001b3
    }
    return h
}

struct LCG {
    var state: UInt64
    mutating func next() -> UInt64 {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return state >> 33
    }
}

for word in ["", "a", "foobar", "rustyswift"] {
    let h = fnv1a(word)
    print("\(word.isEmpty ? "<empty>" : word) \(h) \(h & 0xff) \(h % 16)")
}

var g = LCG(state: 42)
var rolls: [Int] = []
for _ in 0..<6 {
    rolls.append(Int(g.next() % 6) + 1)
}
print(rolls)

var byte: UInt8 = 250
var seen: [UInt8] = []
for _ in 0..<4 {
    byte = byte &+ 3
    seen.append(byte)
}
print(seen)
let small: Int8 = -128
print(small &- 1, small.magnitude, Int8.max &+ 1)
let big = Int.max
print(big &+ 1 == Int.min, big.addingReportingOverflow(1).overflow, (big / 2).addingReportingOverflow(1).overflow)

// abs on borrowed closure parameters (#208)
var nums = [3, -1, -4, 2]
nums.sort { abs($0) < abs($1) }
print(nums)
let ds = [2.5, -0.5, -3.0]
print(ds.sorted { abs($0) > abs($1) })
print(abs(-7), abs(Int8(-3)), abs(-1.5))
let biggest = nums.max { abs($0) < abs($1) }!
print(biggest)

// String.removeSubrange (#210)
var s = "hello, world"
let start = s.index(s.startIndex, offsetBy: 5)
s.removeSubrange(start..<s.endIndex)
print(s)
var t = "abcdef"
t.removeSubrange(t.index(after: t.startIndex)...t.index(t.startIndex, offsetBy: 2))
print(t)
var u = "héllo wörld"
u.removeSubrange(..<u.index(u.startIndex, offsetBy: 6))
print(u)

// FixedWidthInteger bit counts (#214)
let n = 0b1011000
print(n.nonzeroBitCount, n.trailingZeroBitCount, n.leadingZeroBitCount)
print(0.nonzeroBitCount, 0.trailingZeroBitCount, 0.leadingZeroBitCount)
print((-1).nonzeroBitCount, UInt8(6).leadingZeroBitCount, Int32(8).trailingZeroBitCount)
let flags: UInt = 0b1010
print(flags.nonzeroBitCount)

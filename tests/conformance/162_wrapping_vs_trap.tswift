// Integer overflow: wrapping operators &+ &- &* on Int8/UInt8/Int32/Int, the
// ReportingOverflow methods, an FNV-1a hash that relies on wrapping, then a checked += that traps.
// expect-trap
let a: Int8 = 120
print(a &+ 10, a &* 2, Int8.min &- 1)
let u: UInt8 = 250
print(u &+ 10, UInt8(0) &- 1)
let (r, o) = a.addingReportingOverflow(10)
print(r, o)
let (r2, o2) = Int.max.multipliedReportingOverflow(by: 2)
print(r2, o2)
print(Int32.max &+ 1 == Int32.min, (Int.max &+ 1) == Int.min)
var h: UInt32 = 2166136261
for byte in "hi".utf8 {
    h = (h ^ UInt32(byte)) &* 16777619
}
print(h)
var x: Int8 = 100
x += 27
print(x)
x += 1
print("unreachable", x)

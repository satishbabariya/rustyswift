// Overflow operators wrap explicitly; addingReportingOverflow reports.
let m = Int.max
print(m &+ 1 == Int.min)
let u: UInt8 = 255
print(u &+ 1)
print(u &* 2)
let z: UInt8 = 0
print(z &- 1)
let r = Int.max.addingReportingOverflow(1)
print(r.overflow, r.partialValue == Int.min)
let lowest: Int8 = -128
print(lowest &- 1)

// huge_literals.swift with every line that has a syntax error removed, so the rest reaches the lowering
let a = 9223372036854775807
let b = 9223372036854775808
let c = -9223372036854775808
let d: UInt8 = 256
let e: Int8 = -129
let f = 340282366920938463463374607431768211456
let g = 0xFFFF_FFFF_FFFF_FFFF_FFFF
let h = 1e400
let i: Float = 1e100
let l = 1__000
let m = 99999999999999999999999999999999999999999999999999999999999999999999999999999999.5
let n: UInt64 = 18446744073709551616
print(a, b, c, d, e, f, g, h, i, j, k, l, m, n)

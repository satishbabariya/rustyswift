// operators_misuse.swift with every line that has a syntax error removed, so the rest reaches the lowering
let a = 1 + "s"
let b = "s" - "t"
let c = true + false
let d = 1 / 0
let e = 1 % 0
let f = [1] + 1
let g = 1 << 70
let h: UInt8 = 255 + 1
let i = -(-9223372036854775807 - 1)
let l = !5
let m = ~1.5
print(a, b, c, d, e, f, g, h, i, j, k, l, m)

// error: expected `UInt`, found `UInt64`
// not-error: found `UInt`
// not-error: usize
let xs = [1, 2, 3]
let m: UInt64 = 4
print(xs.chunks(m).count())

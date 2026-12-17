func g(_ x: inout Int) -> () -> Int {
    return { x }
}
var n = 1
let h = g(&n)
print(h())

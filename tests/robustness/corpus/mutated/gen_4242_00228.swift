struct S { let x0x: Int; var y: Int }
var s = S(x: 1, y: 2)
s.x = 3
let t = S(x: 1, y: 2)
t.y = 5
struct R { var r: R }
struct M { mutating func m() {} }
let m = M()
m.m()
struct Dup { var a: Int; var a: Int }
struct E1 {}
extension E1 { var stored: Int = 1 }
extension NoSuchType { func f() {} }

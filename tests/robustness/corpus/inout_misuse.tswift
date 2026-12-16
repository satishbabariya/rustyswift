func bump(_ x: inout Int) { x += 1 }
let c = 1
bump(&c)
bump(5)
var v = 1
bump(v)
bump(&v + 1)
bump(&(v))
func twice(_ a: inout Int, _ b: inout Int) { a += b }
twice(&v, &v)
let f = { (x: inout Int) in x = 3 }
var arr = [1, 2]
bump(&arr[5])
bump(&arr.count)

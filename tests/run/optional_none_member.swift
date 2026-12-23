// `Int?.none` and `Optional<Int>.none`: a typed empty Optional
var c = Int?.none
c = 3
let d = [String]?.none
let e: String? = Optional<String>.none
func f(_ x: Double?) -> Double { x ?? -1 }
print(c! + 1, d?.count ?? 0, e ?? "-", f(Double?.none), f(.none), (c ?? 0) * 2)

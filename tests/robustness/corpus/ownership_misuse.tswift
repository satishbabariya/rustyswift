struct Big { var v: [Int] }
let b = Big(v: [1])
let c = b
print(b.v)
func eat(_ x: consuming Big) {}
eat(c)
eat(c)
func look(_ x: borrowing Big) -> Big { x }
let d = copy 5
let e = consume b
let f = borrow 1
var xs = [1, 2]
for x in xs { xs.append(x) }

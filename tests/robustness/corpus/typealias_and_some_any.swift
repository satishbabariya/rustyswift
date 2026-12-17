protocol P { func f() -> Int }
struct S: P { func f() -> Int { 1 } }
typealias Q = P
func a() -> some P { S() }
func b() -> any P { S() }
func c(_ x: some P, _ y: any P) -> Int { x.f() + y.f() }
let xs: [any P] = [S(), S()]
let ys: [some P] = [S()]
print(c(a(), b()), xs.count)

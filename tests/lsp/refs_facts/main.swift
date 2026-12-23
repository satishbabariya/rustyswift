struct A { func bump() -> Int { 1 } }
struct B { func bump() -> Int { 2 } }
let a = A()
let b = B()
print(a.bump(), b.bump(), a.bump())

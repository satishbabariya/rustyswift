protocol Shape { var area: Double { get } }
struct R: Shape { let w: Double; var area: Double { w } }
let a: [any Shape] = [R(w: 2)]
let b: [R] = [R(w: 2)]
let x = a.reduce(0) { $0 + $1.area }
let y = b.reduce(0) { $0 + $1.area }
let z = a.map { $0.area }
print(x, y, z)
let xs = [1, 2, 3]
let avg = xs.reduce(0) { $0 + Double($1) } / 2
print(avg)
let total = a.reduce(0) { $0 + $1.area }
print((total * 100).rounded() / 100)

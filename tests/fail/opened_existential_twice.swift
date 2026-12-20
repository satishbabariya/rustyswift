// error: type 'any Shape' cannot conform to 'Shape'
protocol Shape { func area() -> Double }
struct Sq: Shape { func area() -> Double { 4 } }
func same<T: Shape>(_ a: T, _ b: T) -> Double { a.area() + b.area() }
let s: any Shape = Sq()
print(same(s, s))

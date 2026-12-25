print(10.0.remainder(dividingBy: 3), 5.0.remainder(dividingBy: 3), 7.5.remainder(dividingBy: 3), 4.5.remainder(dividingBy: 3))
print((-5.0).remainder(dividingBy: 3), 5.0.remainder(dividingBy: -3), Float(8).remainder(dividingBy: 3))
var x = 11.0; x.formRemainder(dividingBy: 4); print(x)
func wrap<T: FloatingPoint>(_ a: T, _ p: T) -> T { a.remainder(dividingBy: p) }
print(wrap(370.0, 360.0), wrap(190.0, 360.0))

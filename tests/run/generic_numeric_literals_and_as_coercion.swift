struct V<T: Numeric> { var x: T
    static var zero: V { V(x: .zero) }
    static var one: V { V(x: 1) }
    func scaled(_ k: T) -> V { V(x: x * k) }
}
print(V<Double>.zero.x, V<Int>.one.x, V(x: 2.5).scaled(2).x)
func one<T: Numeric>() -> T { let x: T = 1; return x }
let a: Int = one()
let b = one() as Double
print(a, b)

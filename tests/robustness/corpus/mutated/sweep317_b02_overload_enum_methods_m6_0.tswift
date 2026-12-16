enum Shape {
    case circle(Double), square(Double)
    func scaled(_ k: Int?) -> Shape { scaled(Double(k)) }
    func scaled(_ k: Double) -> Shape {
        switch self {
        case .circle(let r): return .circle(r * k)
        case .square(let s): return .square(s * k)
        }
    }
    static func make(_ r: Double) -> Shape { .circle(r) }
    static func make(_ s: Int) -> Shape { .square(Double(s)) }
}
print(Shape.make(1.0).scaled(2), Shape.make(3).scaled(0.5))

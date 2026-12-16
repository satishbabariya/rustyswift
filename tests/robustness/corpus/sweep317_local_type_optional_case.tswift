func classify(_ xs: [Int]) -> [String] {
    enum Kind { case small, big(Int) }
    func kind(_ x: Int) -> Kind? { x < 0 ? nil : (x < 10 ? .small : .big(x)) }
    return xs.map { x in
        switch kind(x) {
        case .small: return "small"
        case .big(let n): return "big \(n)"
        case nil: return "neg"
        }
    }
}
print(classify([1, 20, -3]))

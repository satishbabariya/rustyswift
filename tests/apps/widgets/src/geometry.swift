struct Rect: CustomStringConvertible, Equatable {
    var x: Int, y: Int, w: Int, h: Int
    static let zero = Rect(x: 0, y: 0, w: 0, h: 0)
    var description: String { "(\(x),\(y) \(w)x\(h))" }
    func contains(_ px: Int, _ py: Int) -> Bool { px >= x && px < x + w && py >= y && py < y + h }
    func inset(_ d: Int) -> Rect { Rect(x: x + d, y: y + d, w: max(0, w - 2 * d), h: max(0, h - 2 * d)) }
}

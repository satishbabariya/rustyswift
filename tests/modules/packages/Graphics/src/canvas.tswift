public struct Canvas {
    public struct Pixel: CustomStringConvertible {
        public var x: Int
        public var y: Int
        public init(x: Int, y: Int) { self.x = x; self.y = y }
        public func moved(by d: Int) -> Pixel { return Pixel(x: x + d, y: y + d) }
        public var description: String { return "(\(x), \(y))" }
    }
    public enum Mode { case fill, stroke }
    struct Cache { var hits: Int }
    public var pixels: [Pixel]
    public var mode: Mode
    var cache: Cache
    public init() { pixels = []; mode = .fill; cache = Cache(hits: 0) }
    public mutating func add(_ p: Pixel) { pixels.append(p) }
}

extension Canvas {
    public struct Brush {
        public var width: Int
        public init(width: Int) { self.width = width }
    }
}

extension Canvas.Pixel {
    public var sum: Int { return x + y }
}

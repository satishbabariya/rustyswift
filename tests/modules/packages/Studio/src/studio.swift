@MainActor
public final class Canvas {
    public var strokes: [String] = []
    public init() {}
    public func draw(_ s: String) {
        strokes.append(s)
    }
    public nonisolated func kind() -> String { "canvas" }
}

@MainActor
public func render(_ c: Canvas) -> String {
    c.strokes.joined(separator: ",")
}

public func describe(_ n: Int) -> String { "\(n) strokes" }

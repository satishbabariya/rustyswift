struct P {
    var v: String
    init(_ x: Int) { v = P.fmt(x) }
    init(_ x: String) { v = P.fmt(x) }
    static func fmt(_ x: Int) -> String { "i\(x)" }
    static func fmt(_ x: String) -> String { "s\(x)" }
}
print(P(1).v, P("a").v)

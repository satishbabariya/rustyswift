public enum Markup {
    case text(String)
    case node(String, [Markup])

    public func render() -> String {
        switch self {
        case .text(let s):
            return s
        case .node(let tag, let children):
            return "<" + tag + ">" + children.map { $0.render() }.joined() + "</" + tag + ">"
        }
    }
}

@resultBuilder
public enum MarkupBuilder {
    public static func buildBlock(_ parts: [Markup]...) -> [Markup] { parts.flatMap { $0 } }
    public static func buildExpression(_ s: String) -> [Markup] { [.text(s)] }
    public static func buildExpression(_ m: Markup) -> [Markup] { [m] }
    public static func buildExpression(_ ms: [Markup]) -> [Markup] { ms }
    public static func buildOptional(_ c: [Markup]?) -> [Markup] { c ?? [] }
    public static func buildEither(first c: [Markup]) -> [Markup] { c }
    public static func buildEither(second c: [Markup]) -> [Markup] { c }
    public static func buildArray(_ c: [[Markup]]) -> [Markup] { c.flatMap { $0 } }
}

public func node(_ tag: String, @MarkupBuilder _ content: () -> [Markup]) -> Markup {
    .node(tag, content())
}

@MarkupBuilder
public func signature(_ name: String) -> [Markup] {
    "-- "
    node("i") { name }
}

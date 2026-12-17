public protocol Renderer {
    func render() async -> String
    func stamp<T: CustomStringConvertible>(_ t: T) -> String
}

open class Doc: Renderer {
    public let title: String
    public init(title: String) { self.title = title }
    open func copy() -> Doc { Doc(title: title) }
    open func draft() -> Doc? { nil }
    open func kind() -> String { "doc" }
    open func stamp<T: CustomStringConvertible>(_ t: T) -> String { kind() + "#" + t.description }
    open func render() async -> String { "<" + title + ">" }
}

open class Memo: Doc {
    public override init(title: String) { super.init(title: title) }
    open override func copy() -> Memo { Memo(title: title + " (copy)") }
    open override func draft() -> Memo { Memo(title: "draft of " + title) }
    open override func kind() -> String { "memo" }
    open override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "memo " + super.stamp(t) }
    open override func render() async -> String { "[" + (await super.render()) + "]" }
}

public func copies(_ docs: [Doc]) -> [String] {
    var out: [String] = []
    for d in borrow docs {
        out.append(d.copy().kind() + ": " + d.copy().title)
    }
    return out
}

// the library's own calls dispatch to a client's overrides
public func rendered(_ docs: [Doc]) async -> String {
    var out = ""
    for d in borrow docs {
        out += await d.render()
    }
    return out
}

// a generic function over the protocol the classes conform to
public func renderOne<R: Renderer>(_ r: R) async -> String {
    (await r.render()) + " " + r.stamp(0)
}

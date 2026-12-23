// `-> Self` members of an open class, and a protocol extension method returning `Self`
public protocol Tagged {
    var tags: [String] { get }
}

extension Tagged {
    public func checked() -> Self { self }
}

open class Builder: Tagged {
    public var tags: [String] = []
    public required init() {}
    open class func start() -> Self { Self() }
    public func tag(_ t: String) -> Self {
        tags.append(t)
        return self
    }
    public func ifTagged() -> Self? { tags.isEmpty ? nil : self }
}

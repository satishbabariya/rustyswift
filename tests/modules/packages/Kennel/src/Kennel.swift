open class Animal: Identifiable {
    public let id: Int
    public init(id: Int) { self.id = id }
    open func sound() -> String { "..." }
}
public final class Dog: Animal {
    public override func sound() -> String { "woof" }
}
public func index<T: Identifiable>(_ xs: [T]) -> [T.ID] { xs.map { $0.id } }

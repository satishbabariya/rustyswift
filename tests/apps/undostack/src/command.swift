protocol Command: AnyObject, CustomStringConvertible {
    var name: String { get }
    func apply(to doc: Document)
    func revert(on doc: Document)
    func merged(with next: Self) -> Self?
    func copy() -> Self
}

extension Command {
    func merged(with next: Self) -> Self? { nil }
    var description: String { name }
}

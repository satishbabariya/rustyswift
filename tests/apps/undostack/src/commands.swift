final class SetValue<V: Equatable>: Command {
    let path: ReferenceWritableKeyPath<Document, V>
    let label: String
    var newValue: V
    var oldValue: V?
    init(_ label: String, _ path: ReferenceWritableKeyPath<Document, V>, _ value: V) {
        self.label = label; self.path = path; self.newValue = value
    }
    var name: String { "set \(label)" }
    func apply(to doc: Document) {
        if oldValue == nil { oldValue = doc[keyPath: path] }
        doc[keyPath: path] = newValue
    }
    func revert(on doc: Document) { if let o = oldValue { doc[keyPath: path] = o } }
    func merged(with next: SetValue<V>) -> SetValue<V>? {
        guard next.label == label else { return nil }
        let m = SetValue(label, path, next.newValue)
        m.oldValue = oldValue
        return m
    }
    func copy() -> SetValue<V> { SetValue(label, path, newValue) }
}

final class InsertLine: Command {
    let text: String
    let index: Int?
    private var at = 0
    init(_ text: String, at index: Int? = nil) { self.text = text; self.index = index }
    var name: String { "insert \"\(text)\"" }
    func apply(to doc: Document) {
        at = min(index ?? doc.lines.count, doc.lines.count)
        doc.lines.insert(text, at: at)
    }
    func revert(on doc: Document) { doc.lines.remove(at: at) }
    func copy() -> InsertLine { InsertLine(text, at: index) }
}

final class Group: Command {
    let name: String
    private(set) var parts: [any Command] = []
    init(_ name: String, _ parts: [any Command]) { self.name = name; self.parts = parts }
    func apply(to doc: Document) { for p in parts { p.apply(to: doc) } }
    func revert(on doc: Document) { for p in parts.reversed() { p.revert(on: doc) } }
    func copy() -> Group { Group(name, parts) }
    var description: String { "\(name){\(parts.map(\.description).joined(separator: ", "))}" }
}

extension Command {
    func absorbing(_ next: any Command) -> (any Command)? {
        guard let n = next as? Self else { return nil }
        return merged(with: n)
    }
}

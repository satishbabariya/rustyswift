// `x[keyPath: k]` (a `V`) where a `V?` is expected: the value, wrapped
final class Doc { var zoom = 100; var title = "Untitled" }
final class SetValue<V> {
    let path: ReferenceWritableKeyPath<Doc, V>
    var old: V?
    let new: V
    init(_ p: ReferenceWritableKeyPath<Doc, V>, _ v: V) { path = p; new = v }
    func apply(_ d: Doc) {
        if old == nil { old = d[keyPath: path] }
        d[keyPath: path] = new
    }
    func revert(_ d: Doc) { if let o = old { d[keyPath: path] = o } }
}
let d = Doc()
let z = SetValue(\Doc.zoom, 150)
let t = SetValue(\Doc.title, "Notes")
z.apply(d); t.apply(d)
print(d.zoom, d.title, z.old ?? 0, t.old ?? "-")
z.revert(d); t.revert(d)
print(d.zoom, d.title)
var o: Int? = nil
o = d[keyPath: \Doc.zoom]
print(o ?? -1)

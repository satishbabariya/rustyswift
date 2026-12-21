// error: a requirement of class-constrained protocol 'Indexed' with 'Self' inside another type, or that is generic, `throws`, `async` or settable, and takes or returns 'Self', is not supported in rustyswift yet
// not-error: E0308
// not-error: E0277
// not-error: E0038
protocol Indexed: AnyObject {
    var key: String { get }
    func index() -> [String: Self]
}
final class L: Indexed {
    let key = "l"
    func index() -> [String: L] { [key: self] }
}
let l = L()
print(l.index().keys.sorted())

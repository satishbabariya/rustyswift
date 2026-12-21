// error: a requirement of class-constrained protocol 'Visiting' with 'Self' in a function type or a dictionary's key, or that is generic, `async` or settable and takes or returns 'Self', is not supported in rustyswift yet
// not-error: E0308
// not-error: E0277
// not-error: E0038
protocol Visiting: AnyObject {
    var key: String { get }
    func visit(_ f: (Self) -> Void)
}
final class L: Visiting {
    let key = "l"
    func visit(_ f: (L) -> Void) { f(self) }
}
L().visit { print($0.key) }

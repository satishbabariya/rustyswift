// error: class 'L' has no witness of its own for requirement 'me', which takes or returns 'Self': a protocol extension's implementation of it is not supported in rustyswift yet
// not-error: E0308
// not-error: E0277
// not-error: E0046
protocol Named: AnyObject {
    var name: String { get }
    func me() -> Self
}
extension Named {
    func me() -> Self { self }
}
final class L: Named {
    let name = "l"
}
print(L().me().name)

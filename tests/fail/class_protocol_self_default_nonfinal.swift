// error: protocol 'Maker' requirement 'again()' cannot be satisfied by a non-final class ('B') because it uses 'Self' in a non-parameter, non-result type position
protocol Maker: AnyObject {
    func again() -> [Self]
}
extension Maker {
    func again() -> [Self] { [self] }
}
class B: Maker {}

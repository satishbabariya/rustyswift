public struct Account: Identifiable {
    public let id: String
    public var balance: Int
    public init(id: String, balance: Int) { self.id = id; self.balance = balance }
}
public final class Ledger: Identifiable {
    public let id: Int
    public init(id: Int) { self.id = id }
}
public func lookup<T: Identifiable>(_ xs: [T]) -> [T.ID: T] {
    var d: [T.ID: T] = [:]
    for x in xs { d[x.id] = x }
    return d
}

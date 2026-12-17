public enum Bad: Error { case negative }

open class Account {
    public let owner: String
    open var balance: Int = 0
    public required init(owner: String) { self.owner = owner }
    public init(owner: String, start: Int) throws {
        if start < 0 { throw Bad.negative }
        self.owner = owner
        balance = start
    }
    public convenience init() { self.init(owner: "anon") }
    open func describe() -> String { "\(owner): \(balance)" }
}

public func report(_ a: borrowing Account) -> String { "[" + a.describe() + "]" }
public func total(_ xs: [Account]) -> Int { xs.reduce(0) { $0 + $1.balance } }

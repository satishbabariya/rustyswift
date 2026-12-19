public protocol Store {
    associatedtype Key: Hashable
    associatedtype Value
    func get(_ k: Key) -> Value?
    mutating func put(_ k: Key, _ v: Value)
}
public struct MemStore<K: Hashable, V>: Store {
    var data: [K: V] = [:]
    public init() {}
    public func get(_ k: K) -> V? { data[k] }
    public mutating func put(_ k: K, _ v: V) { data[k] = v }
    public var count: Int { data.count }
}
public enum Token: Equatable {
    case number(Int)
    case word(String)
    case op(Character)
}
public func tokenize(_ s: String, keepOps: Bool = true) -> [Token] {
    var out: [Token] = []
    for part in s.split(separator: " ") {
        if let n = Int(part) { out.append(.number(n)) }
        else if part.count == 1, let c = part.first, "+-*/".contains(c) { if keepOps { out.append(.op(c)) } }
        else { out.append(.word(String(part))) }
    }
    return out
}
extension String {
    public func shout() -> String { uppercased() + "!" }
}
extension Array where Element == Int {
    public var total: Int { reduce(0, +) }
}
infix operator <+>: AdditionPrecedence
public func <+> (a: [Int], b: [Int]) -> [Int] { zip(a, b).map { $0 + $1 } }
open class Account {
    public let owner: String
    public private(set) var balance: Int
    public init(owner: String, balance: Int = 0) { self.owner = owner; self.balance = balance }
    open func fee() -> Int { 1 }
    public func withdraw(_ x: Int) -> Bool {
        let need = x + fee()
        guard need <= balance else { return false }
        balance -= need
        return true
    }
}

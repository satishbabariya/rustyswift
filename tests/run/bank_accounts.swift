// Accounts: a class hierarchy behind a CustomStringConvertible-refining protocol, typed and
// untyped catches, error downcasts, a value-type ledger passed inout
protocol Account: AnyObject, CustomStringConvertible {
    var id: String { get }
    var balance: Int { get set }
    func monthEnd()
}
extension Account { var description: String { "\(id): \(balance)" } }
class Checking: Account {
    let id: String; var balance: Int; let fee: Int
    init(id: String, balance: Int, fee: Int = 5) { self.id = id; self.balance = balance; self.fee = fee }
    func monthEnd() { balance -= fee }
}
final class Savings: Checking {
    let rate: Double
    init(id: String, balance: Int, rate: Double) { self.rate = rate; super.init(id: id, balance: balance, fee: 0) }
    override func monthEnd() { super.monthEnd(); balance += Int(Double(balance) * rate) }
}
struct Ledger {
    private(set) var entries: [(from: String, to: String, amount: Int)] = []
    mutating func record(_ f: String, _ t: String, _ a: Int) { entries.append((f, t, a)) }
    func total(for id: String) -> Int { entries.reduce(0) { $0 + ($1.to == id ? $1.amount : 0) - ($1.from == id ? $1.amount : 0) } }
}
enum TxError: Error, Equatable { case noFunds(need: Int), sameAccount }
func transfer(_ a: Account, _ b: Account, _ amt: Int, ledger: inout Ledger) throws {
    guard a !== b else { throw TxError.sameAccount }
    guard a.balance >= amt else { throw TxError.noFunds(need: amt - a.balance) }
    a.balance -= amt; b.balance += amt
    ledger.record(a.id, b.id, amt)
}
let accts: [Account] = [Checking(id: "chk", balance: 100), Savings(id: "sav", balance: 1000, rate: 0.01)]
var ledger = Ledger()
for (x, y, amt) in [(0, 1, 30), (1, 0, 500), (0, 0, 1), (0, 1, 10_000)] {
    do { try transfer(accts[x], accts[y], amt, ledger: &ledger) }
    catch TxError.noFunds(let need) { print("short by", need) }
    catch { print("error:", error, error as? TxError == .sameAccount) }
}
accts.forEach { $0.monthEnd() }
print(accts, ledger.total(for: "chk"), ledger.entries.count, ledger.entries.last!.amount)
let rich = accts.filter { $0.balance > 500 }.map(\.id)
print(rich, accts.map(\.balance).reduce(0, +), accts.contains { $0 is Savings })

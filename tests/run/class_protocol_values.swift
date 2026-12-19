// Values of a class-constrained protocol (`protocol P: AnyObject`): casts from optional
// values, settable requirements through `any P` and `self` in an extension, closures over
// `[P]` and dictionary values.
protocol Acc: AnyObject { var id: String { get } }
class C: Acc { let id: String; init(_ i: String) { id = i } }
final class S: C { func hi() -> String { "hi \(id)" } }
let xs: [Acc] = [C("a"), S("b")]
for x in xs { if let s = x as? S { print(s.hi()) }; print(x is S) }
let d: [String: Acc] = ["b": S("b"), "a": C("a")]
print((d["b"] as? S)?.hi() ?? "none", d["z"] as? S == nil, d["a"] as? S == nil)
let o: Acc? = xs.first
print(o is S, xs.last is S)
print(d.values.map { $0.id }.sorted())
print(xs.sorted { $0.id > $1.id }.map { $0.id })

protocol Account: AnyObject {
    var id: String { get }
    var balance: Double { get set }
    func monthlyFee() -> Double
}
extension Account {
    func applyFee() { balance -= monthlyFee() }
    var summary: String { "\(id): \(balance)" }
}
class Checking: Account {
    let id: String
    var balance: Double
    init(id: String, balance: Double) { self.id = id; self.balance = balance }
    func monthlyFee() -> Double { balance < 100 ? 5 : 0 }
    deinit { print("closing \(id)") }
}
final class Savings: Checking {
    var rate: Double
    init(id: String, balance: Double, rate: Double) { self.rate = rate; super.init(id: id, balance: balance) }
    override func monthlyFee() -> Double { 0 }
    func accrue() { balance += balance * rate }
}
class Bank {
    private(set) var accounts: [String: Account] = [:]
    func open(_ a: Account) { accounts[a.id] = a }
    func close(_ id: String) { accounts[id] = nil }
    func transfer(_ amt: Double, from: String, to: String) throws {
        guard let a = accounts[from], let b = accounts[to] else { throw BankError.noAccount }
        guard a.balance >= amt else { throw BankError.insufficient(a.balance) }
        a.balance -= amt; b.balance += amt
    }
    var total: Double { accounts.values.reduce(0) { $0 + $1.balance } }
}
enum BankError: Error { case noAccount, insufficient(Double) }
func bankDemo() {
let bank = Bank()
bank.open(Checking(id: "c1", balance: 50))
bank.open(Savings(id: "s1", balance: 1000, rate: 0.01))
do {
    try bank.transfer(30, from: "s1", to: "c1")
    try bank.transfer(500, from: "c1", to: "s1")
} catch BankError.insufficient(let have) { print("insufficient:", have) } catch { print(error) }
for a in bank.accounts.values.sorted(by: { $0.id < $1.id }) { a.applyFee(); print(a.summary) }
(bank.accounts["s1"] as? Savings)?.accrue()
print(bank.accounts["s1"]!.balance, bank.total)
bank.close("c1")
print(bank.accounts.count)
}
bankDemo()

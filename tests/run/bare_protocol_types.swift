enum TxError: Error, Equatable { case insufficient(needed: Double), frozen, unknownAccount(Int) }
protocol Ledger { func record(_ s: String) }
final class MemLedger: Ledger { var lines: [String] = []; func record(_ s: String) { lines.append(s) } }
struct Account { let id: Int; var balance: Double; var frozen = false }
final class Bank {
    private var accounts: [Int: Account] = [:]
    let ledger: Ledger
    init(ledger: Ledger) { self.ledger = ledger }
    func open(_ id: Int, _ b: Double) { accounts[id] = Account(id: id, balance: b) }
    func freeze(_ id: Int) { accounts[id]?.frozen = true }
    func transfer(_ amt: Double, from: Int, to: Int) throws {
        guard var a = accounts[from] else { throw TxError.unknownAccount(from) }
        guard var b = accounts[to] else { throw TxError.unknownAccount(to) }
        guard !a.frozen else { throw TxError.frozen }
        guard a.balance >= amt else { throw TxError.insufficient(needed: amt - a.balance) }
        a.balance -= amt; b.balance += amt
        accounts[from] = a; accounts[to] = b
        ledger.record("\(from)->\(to): \(amt)")
    }
    func balance(_ id: Int) -> Double? { accounts[id]?.balance }
}
let led = MemLedger()
let bank = Bank(ledger: led)
bank.open(1, 100); bank.open(2, 50)
let ops: [(Double, Int, Int)] = [(30, 1, 2), (200, 2, 1), (10, 3, 1), (5, 2, 1)]
for (amt, f, t) in ops {
    do { try bank.transfer(amt, from: f, to: t); print("ok") }
    catch TxError.insufficient(let n) { print("short by \(n)") }
    catch let e as TxError { print("failed: \(e)") }
    catch { print("other") }
}
bank.freeze(1)
let r = Result { try bank.transfer(1, from: 1, to: 2) }
if case .failure(let e) = r { print(e, (e as? TxError) == .frozen) }
print(led.lines, bank.balance(1) ?? -1, bank.balance(2)!)
let total = [1, 2].compactMap(bank.balance).reduce(0, +)
print(total)
protocol Shape { var area: Double { get } }
struct Sq: Shape { var area: Double { 4 } }
struct Circle: Shape { var r: Double; var area: Double { 3 * r * r } }
struct Holder { let s: Shape; var extra: [Shape] = [] }
func show(_ s: Shape) { print(s.area) }
func biggest(_ xs: [Shape]) -> Shape? { xs.max { $0.area < $1.area } }
let h = Holder(s: Sq(), extra: [Circle(r: 1), Sq()])
show(h.s)
if let b = biggest(h.extra) { print(b is Circle, b as? Sq == nil) }
let maybe: Shape? = h.extra.first
print(maybe.map { $0.area } ?? 0)
extension Shape { func twice() -> Double { area * 2 } }
print(h.extra.map { $0.twice() })

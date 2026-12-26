// bank ledger with protocols, errors, generics, closures stored in dictionaries
enum LedgerError: Error, Equatable { case insufficient(needed: Int, available: Int), unknownAccount(String), frozen }
protocol Account: AnyObject { var id: String { get }; var balance: Int { get set }; var isFrozen: Bool { get } }
final class Checking: Account { let id: String; var balance: Int; var isFrozen = false; init(_ id: String, _ b: Int) { self.id = id; balance = b } }
final class Savings: Account { let id: String; var balance: Int; let rate: Int; var isFrozen: Bool { false }
    init(_ id: String, _ b: Int, rate: Int) { self.id = id; balance = b; self.rate = rate }
    func accrue() { balance += balance * rate / 100 } }
struct Ledger {
    private var accounts: [String: any Account] = [:]
    private(set) var log: [String] = []
    mutating func open(_ a: any Account) { accounts[a.id] = a; log.append("open \(a.id)") }
    func account(_ id: String) throws -> any Account { guard let a = accounts[id] else { throw LedgerError.unknownAccount(id) }; return a }
    mutating func transfer(_ amt: Int, from: String, to: String) throws {
        let a = try account(from), b = try account(to)
        guard !a.isFrozen else { throw LedgerError.frozen }
        guard a.balance >= amt else { throw LedgerError.insufficient(needed: amt, available: a.balance) }
        a.balance -= amt; b.balance += amt
        log.append("\(from)->\(to) \(amt)")
    }
    var total: Int { accounts.values.reduce(0) { $0 + $1.balance } }
    func report() -> String { accounts.keys.sorted().map { "\($0)=\(accounts[$0]!.balance)" }.joined(separator: " ") }
}
var l = Ledger()
let chk = Checking("chk", 100); let sav = Savings("sav", 1000, rate: 5)
l.open(chk); l.open(sav)
let ops: [(Int, String, String)] = [(50, "chk", "sav"), (80, "chk", "sav"), (200, "sav", "chk"), (10, "zzz", "chk")]
for (amt, f, t) in ops {
    do { try l.transfer(amt, from: f, to: t) }
    catch LedgerError.insufficient(let n, let a) { print("short: need \(n) have \(a)") }
    catch let e as LedgerError { print("ledger error", e) }
    catch { print(error) }
}
sav.accrue(); chk.isFrozen = true
do { try l.transfer(1, from: "chk", to: "sav") } catch { print(error as? LedgerError == .frozen) }
print(l.report(), l.total); print(l.log)
var handlers: [String: (Int) -> String] = ["double": { "\($0 * 2)" }, "neg": { "\(-$0)" }]
handlers["hex"] = { String($0, radix: 16) }
for k in handlers.keys.sorted() { print(k, handlers[k]!(255)) }
let r: Result<Int, LedgerError> = Result { try l.account("sav").balance }.mapError { $0 as! LedgerError }
switch r { case .success(let b): print("sav", b); case .failure(let e): print(e) }

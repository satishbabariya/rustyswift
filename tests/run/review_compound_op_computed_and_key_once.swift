final class Money { let cents: Int; init(cents: Int) { self.cents = cents }
    static func += (a: inout Money, b: Money) { a = Money(cents: a.cents + b.cents) } }
final class Wallet { private var store = Money(cents: 0); var m: Money { get { store } set { print("set", newValue.cents); store = newValue } } }
final class H { var wallet = Wallet(); let fixed = Wallet() }
let h = H()
h.wallet.m += Money(cents: 2); h.fixed.m += Money(cents: 5)
print(h.wallet.m.cents, h.fixed.m.cents)
protocol T: AnyObject { var on: Bool { get set } }
final class L: T { var on = false }
final class R { var d: [String: any T] = ["a": L(), "b": L()]; var calls = 0
    func key() -> String { calls += 1; return calls == 1 ? "a" : "b" }
    func go() { d[key()]?.on.toggle() } }
let r = R(); r.go()
print(r.d["a"]!.on, r.d["b"]!.on, r.calls)
var log: [Int] = []
let f: (Int) -> Void = { (log.append($0)) }
f(1); f(2); print(log)

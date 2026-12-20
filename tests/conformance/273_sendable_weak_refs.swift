// `weak` and `unowned` references to `Sendable` classes, and class-constrained protocols that
// refine `Sendable`: their existentials hold `Sendable` class objects.

protocol Service: AnyObject, Sendable {
    var name: String { get }
    func handle(_ n: Int) -> Int
}

final class Doubler: Service {
    let name = "doubler"
    func handle(_ n: Int) -> Int { n * 2 }
    deinit { print("deinit doubler") }
    func describer() -> () -> String {
        return { [weak self] in self?.name ?? "gone" }
    }
    func unownedDescriber() -> () -> String {
        return { [unowned self] in "unowned " + self.name }
    }
}

final class Adder: Service {
    let name: String
    let k: Int
    init(k: Int) {
        self.k = k
        name = "adder\(k)"
    }
    func handle(_ n: Int) -> Int { n + k }
    deinit { print("deinit \(name)") }
}

final class Account: Sendable, CustomStringConvertible {
    let id: Int
    init(id: Int) { self.id = id }
    var description: String { "Account(\(id))" }
    deinit { print("deinit account \(id)") }
}

// an `unowned let` in a Sendable class
final class Statement: Sendable {
    unowned let account: Account
    let total: Int
    init(account: Account, total: Int) {
        self.account = account
        self.total = total
    }
    func line() -> String { "\(account.id): \(total)" }
}

final class Router {
    weak var primary: (any Service)?
    weak var audited: Account?
    unowned var fallback: Doubler
    var all: [any Service] = []
    init(fallback: Doubler) { self.fallback = fallback }
}

func weakAccounts() {
    var a: Account? = Account(id: 1)
    let s = Statement(account: a!, total: 250)
    print(s.line())
    weak var w = a
    print(w?.id ?? -1, w === a, w as Any)
    let read = { [weak a] in a?.description ?? "nil" }
    print(read())
    a = nil
    print(w == nil, read())
}

func services() {
    let d = Doubler()
    let router = Router(fallback: d)
    var adder: Adder? = Adder(k: 3)
    router.primary = adder
    router.all = [d, adder!]
    print(router.primary?.name ?? "none", router.all.map { $0.handle(10) })
    print(router.all[0] === d, router.all[1] is Adder, router.all[0] is Adder)
    if let a = router.all[1] as? Adder { print("adder k:", a.k) }
    let first: any Service = router.all[0]
    print(first.name, (first as! Doubler).handle(21), router.fallback.name)
    router.all.removeLast()
    adder = nil
    print(router.primary == nil, router.all.count)
    let describe = d.describer()
    let describeUnowned = d.unownedDescriber()
    print(describe(), describeUnowned())
}

func generic<T: Service>(_ s: T) -> String {
    "\(s.name):\(s.handle(1))"
}

func existential(_ s: any Service) -> String {
    weak var w = s
    return w?.name ?? "nil"
}

weakAccounts()
services()
print(generic(Adder(k: 7)))
print(existential(Doubler()))
print("done")

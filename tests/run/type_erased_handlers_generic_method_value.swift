// generic protocol-oriented event system with associated types and type erasure
protocol Event { static var name: String { get } }
struct Login: Event { static let name = "login"; let user: String }
struct Purchase: Event { static let name = "purchase"; let amount: Int }
protocol Handler { associatedtype E: Event; func handle(_ e: E) -> String }
struct AnyHandler<E: Event> {
    private let body: (E) -> String
    init<H: Handler>(_ h: H) where H.E == E { body = h.handle }
    init(_ f: @escaping (E) -> String) { body = f }
    func callAsFunction(_ e: E) -> String { body(e) }
}
struct Greeter: Handler { func handle(_ e: Login) -> String { "hi \(e.user)" } }
struct Auditor<E: Event>: Handler { let tag: String; func handle(_ e: E) -> String { "[\(tag)] \(E.name)" } }
final class Bus<E: Event> {
    private var handlers: [AnyHandler<E>] = []
    func on<H: Handler>(_ h: H) where H.E == E { handlers.append(AnyHandler(h)) }
    func on(_ f: @escaping (E) -> String) { handlers.append(AnyHandler(f)) }
    func emit(_ e: E) -> [String] { handlers.map { $0(e) } }
}
let logins = Bus<Login>()
logins.on(Greeter()); logins.on(Auditor<Login>(tag: "sec")); logins.on { "len \($0.user.count)" }
print(logins.emit(Login(user: "ann")))
let buys = Bus<Purchase>()
var total = 0
buys.on { total += $0.amount; return "total \(total)" }
buys.on(Auditor(tag: "fin"))
for a in [5, 10, 20] { print(buys.emit(Purchase(amount: a))) }
print(Login.name, Purchase.name)

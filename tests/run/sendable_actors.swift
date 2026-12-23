// Actors are Sendable in Swift. Until they run on the threaded runtime they are `Rc`s, so
// `T: Sendable` is `T: SwiftSendable`, an auto trait actors implement
// (docs/design/proposals/multithreaded-concurrency.md §3): an actor, a struct or a Sendable
// class holding one, and a task handle all satisfy it.
actor Account {
    var balance = 0
    func deposit(_ x: Int) { balance += x }
}

actor Box<T: Sendable> {
    var items: [T] = []
    func put(_ x: T) { items.append(x) }
    func count() -> Int { items.count }
}

struct Wallet {
    let owner: String
    let account: Account
}

final class Bank: Sendable {
    let name: String
    let main: Account
    init(name: String, main: Account) { self.name = name; self.main = main }
}

protocol Named: Sendable {
    var label: String { get }
}
actor Clerk: Named {
    nonisolated var label: String { "clerk" }
}

func share<T: Sendable>(_ value: T) -> T { value }
func labels(_ xs: [any Named]) -> [String] { xs.map { $0.label } }
func describe<N: Named>(_ n: N) -> String { n.label }

let account = share(Account())
await account.deposit(5)
let wallet = share(Wallet(owner: "ann", account: account))
await wallet.account.deposit(10)
let bank = share(Bank(name: "first", main: account))
await bank.main.deposit(1)
print(wallet.owner, bank.name, await account.balance)

let box = share(Box<Wallet>())
await box.put(wallet)
print(await box.count())

let clerk = Clerk()
print(labels([clerk, share(clerk)]), describe(clerk))

let task = share(Task { await account.balance * 2 })
print(await task.value)

let all: [any Sendable] = [1, "two", account]
print(all.count)

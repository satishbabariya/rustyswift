import Records

struct Customer: Identifiable { let id: Int; let name: String }

func ids<T: Identifiable>(_ xs: [T]) -> [T.ID] { xs.map { $0.id } }

let accounts = [Account(id: "a1", balance: 10), Account(id: "b2", balance: 25)]
print(lookup(accounts)["b2"]?.balance ?? 0)
print(ids(accounts))
print(lookup([Customer(id: 7, name: "Ann")])[7]?.name ?? "-")
print(lookup([Ledger(id: 3), Ledger(id: 1)]).keys.sorted())
print(ids([Ledger(id: 5)]))

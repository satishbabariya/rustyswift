// `Vault()` (every stored property has a default) is usable from any file; its
// `fileprivate` property, and `Ledger`'s memberwise initializer, are not.
struct Vault {
    fileprivate var code = 1234
    func label() -> String { "vault \(code)" }
}

struct Ledger {
    fileprivate var entries: [Int]
    var count: Int { entries.count }
}

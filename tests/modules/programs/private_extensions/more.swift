extension Vault {
    private func bonus() -> Int { 1 }
    private var label: String { "extra" }
}
extension Vault {
    func extra() -> String { "\(label) \(open() + bonus())" }
}

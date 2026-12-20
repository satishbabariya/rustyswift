extension Vault {
    private func hidden() -> Int { 1 }
    func extra() -> Int { code + hidden() }
}

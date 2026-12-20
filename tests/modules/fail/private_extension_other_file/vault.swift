struct Vault {
    private var code = 1234
    func open() -> Int {
        code + hidden()
    }
}

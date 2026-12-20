struct Vault {
    private var code: Int
    init() { code = 1234 }
    func open() -> Int { code }
    mutating func store(_ x: Int) { code += x }
}
extension Vault {
    func audit() -> String { "code \(code)" }
}

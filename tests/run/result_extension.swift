// `extension Result` without generic arguments: `Success` and `Failure` are its parameters
enum ParseError: Error { case bad(String) }
func parse(_ s: String) -> Result<Int, ParseError> {
    guard let v = Int(s) else { return .failure(.bad(s)) }
    return .success(v)
}
extension Result {
    var isOK: Bool { if case .success = self { return true } else { return false } }
    func valueOr(_ d: Success) -> Success { (try? get()) ?? d }
    var errorText: String {
        switch self {
        case .success: return "-"
        case .failure(let e): return "\(e)"
        }
    }
}
let rs = ["1", "x", "3"].map(parse)
print(rs.filter { $0.isOK }.count)
print(rs.map { $0.valueOr(0) }, rs.map(\.errorText))

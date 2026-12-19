// a nested function that changes locals its enclosing function also uses
enum Token: Equatable, CustomStringConvertible {
    case num(Int), op(Character)
    var description: String {
        switch self {
        case .num(let n): return "\(n)"
        case .op(let c): return String(c)
        }
    }
}
func tokenize(_ s: String) -> [Token] {
    var out: [Token] = []
    var buf = ""
    func flush() {
        if !buf.isEmpty { out.append(.num(Int(buf)!)); buf = "" }
    }
    for ch in s {
        switch ch {
        case "0"..."9": buf.append(ch)
        case "+", "-", "*": flush(); out.append(.op(ch))
        default: flush()
        }
    }
    flush()
    return out
}
print(tokenize("12+3 * 45-6"))
func histogram(_ xs: [Int]) -> String {
    var counts: [Int: Int] = [:]
    var total = 0
    func add(_ x: Int, times: Int = 1) {
        counts[x, default: 0] += times
        total += times
    }
    for x in xs { add(x) }
    add(0, times: 3)
    return counts.keys.sorted().map { "\($0):\(counts[$0]!)" }.joined(separator: " ") + " total=\(total)"
}
print(histogram([1, 2, 2, 5]))
// one that only reads stays a closure, and one used as a value too
func scaled(_ xs: [Int], by k: Int) -> [Int] {
    func times(_ x: Int) -> Int { x * k }
    return xs.map(times)
}
print(scaled([1, 2, 3], by: 4))

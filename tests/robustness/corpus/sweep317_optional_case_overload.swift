enum Token { case num(Int), op(Character), end }
func describe(_ t: Token?) -> String {
    switch t {
    case .num(let n): return "num \(n)"
    case .op(let c): return "op \(c)"
    case .end: return "end"
    case nil: return "nil"
    }
}
func describe(_ ts: [Token?]) -> String { ts.map { describe($0) }.joined(separator: ",") }
print(describe(.num(3)), describe([.op("+"), nil, .end]))

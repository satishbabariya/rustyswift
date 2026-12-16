struct Parser {
    enum Node { case leaf(Int), pair(Int, Int) }
    static func parse(_ s: String) -> Node? {
        let parts = s.split(separator: ",").compactMap { Int($0) }
        switch parts.count { case 1: return .leaf(parts[0]); case 2: return .pair(parts[0], parts[1]); default: return nil }
    }
}
for s in ["1", "2,3", "x"] {
    switch Parser.parse(s) {
    case .leaf(let a): print("leaf", a)
    case .pair(let a, let b): print("pair", a + b)
    case nil: print("bad")
    }
}

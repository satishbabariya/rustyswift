// Variadic parameters, fallthrough, and for-case pattern loops.
func sum(_ xs: Int...) -> Int {
    xs.reduce(0) { $0 + $1 }
}
print(sum(), sum(1), sum(1, 2, 3, 4))

func describe(_ n: Int) -> String {
    var parts: [String] = []
    switch n {
    case 0:
        parts.append("zero")
        fallthrough
    case 1:
        parts.append("small")
    default:
        parts.append("big")
    }
    return parts.joined(separator: "+")
}
print(describe(0), describe(1), describe(9))

let values: [Int?] = [1, nil, 3, nil, 5]
for case let v? in values {
    print(v, terminator: " ")
}
print()

enum Msg {
    case text(String), ping
}
let msgs: [Msg] = [.text("a"), .ping, .text("b")]
for case .text(let s) in msgs {
    print(s)
}

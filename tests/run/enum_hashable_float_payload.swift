// A Hashable enum with Double payloads (Rust's f64 is not Hash/Eq): synthesized hashing and
// equality follow Swift (0.0 == -0.0).
enum Value: Hashable {
    case number(Double)
    case text(String)
    case pair(Double, label: String)
    case none
}

var seen: Set<Value> = []
for v in [Value.number(1.5), .text("x"), .number(1.5), .pair(2, label: "p"), .number(0.0), .number(-0.0), .none, .none, .pair(2, label: "p")] {
    if seen.insert(v).inserted { print("new", v) } else { print("dup", v) }
}
print(seen.count)
var counts: [Value: Int] = [:]
counts[.number(3), default: 0] += 1
counts[.number(3), default: 0] += 1
print(counts[.number(3)]!, Value.number(2) == .number(2.0), Value.text("a") == .text("b"))

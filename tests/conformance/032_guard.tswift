// guard for early exits in functions and loops.
func process(_ input: String?) -> String {
    guard let text = input else { return "no input" }
    guard !text.isEmpty else { return "empty" }
    guard let n = Int(text), n >= 0 else { return "not a natural number: \(text)" }
    return "ok \(n * 2)"
}

for s in ["21", "", "-3", "abc"] {
    print(process(s))
}
print(process(nil))

func firstNegative(_ xs: [Int]) -> Int? {
    for x in xs {
        guard x >= 0 else { return x }
    }
    return nil
}
print(firstNegative([1, 2, -7, -1]))
print(firstNegative([1]))

var total = 0
for v in [5, -1, 10, -20, 3] {
    guard v > 0 else { continue }
    total += v
}
print(total)

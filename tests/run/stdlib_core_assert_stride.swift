// `stride`, `precondition`, `assert`, `fatalError` and `readLine` come from `stdlib/` (written in
// RustySwift, the crate `rustyswift_core`), not from the Rust runtime.
for i in stride(from: 0, to: 10, by: 3) { print(i, terminator: " ") }
print()
for i in stride(from: 9, through: 0, by: -3) { print(i, terminator: " ") }
print()
print(Array(stride(from: 0.0, through: 1.0, by: 0.25)))
print(Array(stride(from: 5, to: 0, by: -2)), Array(stride(from: 0, to: 0, by: 1)))
let small = Array(stride(from: Int8(1), to: 7, by: 2))
print(small)
precondition(1 < 2, "never shown")
precondition(true)
assert(1 < 2, "never shown")
assert(true)
// Lines from standard input, without `\n` or `\r\n`; `nil` at the end.
var lines: [String] = []
while let line = readLine() {
    lines.append(line)
}
print(lines, lines.map { $0.count })
print(readLine() == nil)
func check(_ n: Int) -> Int {
    guard n >= 0 else { fatalError("negative: \(n)") }
    return n * 2
}
print(check(21))

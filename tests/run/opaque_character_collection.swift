// `some Collection<Character>` results, which a String can be
func word() -> some Collection<Character> { "hello" }
func up() -> some BidirectionalCollection<Character> { "abc" }
let w = word()
var n = 0
for c in w { if c == "l" { n += 1 } }
print(w.count, n, w.first!, Array(w), String(word()), up().last!, w.map { $0.isLetter }.count)
print(w.contains("e"), w.filter { $0 != "l" }.count, w.isEmpty)

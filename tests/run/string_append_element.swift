// `s += words[i]` appends the element in place; the index is evaluated once, before the access.
var n = 0
func next() -> Int { n += 1; return n }
let words = ["a", "bc", "def"]
var s = ""
for i in 0..<3 { s += words[i] }
s += words[next() % 3]
print(s)
var ws = ["x", "y"]
ws[0] = "xy"
var t = "-"
t += ws[0]
func f(_ xs: borrowing [String], _ k: Int) -> String {
    var r = ""
    r += xs[k]
    return r
}
func g(_ xs: inout [String]) {
    var r = "<"
    r += xs[1]
    xs[0] = r
}
g(&ws)
print(ws, t, f(words, 2))
struct S {
    var parts = ["p", "q"]
    var out = ""
    mutating func run() { out += parts[1] }
}
var st = S()
st.run()
print(st.out)
var log = ""
func pick(_ i: Int) -> Int { log += "pick\(i) "; return i }
var acc = "="
acc += words[pick(0)]
acc += words[pick(2)]
print(acc, log)

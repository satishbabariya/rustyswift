// flags: --no-implicit-copies
// (the explicit model; with implicit copies this compiles: tests/run/implicit_copies_default.swift)
// error: switch over a borrow
// not-error: ref w
enum Token { case word(String), end }
let t = Token.word("x")
switch t {
case .word(let w): print(w)
case .end: print("end")
}
print(t)

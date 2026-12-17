// flags: --no-implicit-copies
// (the explicit model; with implicit copies this compiles: tests/run/implicit_copies_default.swift)
// error: borrow of moved value: `a`
struct Box2 {
    var v: [Int]
}
func take(_ b: consuming Box2) {}
let a = Box2(v: [1])
take(a)
print(a.v)

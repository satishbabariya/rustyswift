// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// A `for` loop over class references does not release the objects one by one (#394): a variable
// keeps its objects until the end of its scope, and a temporary sequence keeps them until the
// loop ends, as Swift's iterator keeps the collection's buffer. The objects live in functions,
// since Swift never releases a top-level variable's. A dictionary's elements are typed
// `(key: K, value: V)`, so `v.n` reaches the field of a class with subclasses.
class Res {
    let n: Int
    init(_ n: Int) { self.n = n }
    deinit { print("release \(n)") }
}

class Sub: Res {}

func make(_ ns: [Int]) -> [Res] { ns.map { Res($0) } }

func overVariable() {
    let rs: [Res] = [Res(1), Sub(2), Res(3)]
    for r in rs {
        print("visit \(r.n)")
    }
    print("after the loop: \(rs.count)")
}

func overTemporary() {
    for r in make([4, 5]) {
        print("visit \(r.n)")
    }
    print("after the loop")
}

func withBreak() {
    for r in make([6, 7, 8]) {
        if r.n == 7 { break }
        print("visit \(r.n)")
    }
    print("after the loop")
}

func optionals() {
    let os: [Res?] = [Res(9), nil]
    for o in os {
        print("visit \(o?.n ?? 0)")
    }
    print("after the loop")
}

func dictionary() {
    let d = ["k": Res(10)]
    for (k, v) in d {
        print("visit \(k) \(v.n)")
    }
    for e in d {
        print("visit \(e.key) \(e.value.n)")
    }
    print("after the loop: \(d.count)")
}

overVariable()
print("--")
overTemporary()
print("--")
withBreak()
print("--")
optionals()
print("--")
dictionary()

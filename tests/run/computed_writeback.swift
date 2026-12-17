// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// A change below a property with a setter is get, change, set (#366).

struct Inner {
    var q = 0
    var list: [Int] = []
}

struct S {
    var store: [Int] = []
    var inner = Inner()
    var p: [Int] {
        get { store }
        set { print("set p", newValue); store = newValue }
    }
    var b: Inner {
        get { inner }
        set { print("set b"); inner = newValue }
    }
    var maybe: [Int]? {
        get { store.isEmpty ? nil : store }
        set { store = newValue ?? [] }
    }
    mutating func push(_ x: Int) { p.append(x) }
}

func bump(_ xs: inout [Int]) { xs.append(100) }
func next() -> Int {
    print("next")
    return 0
}

var s = S()
s.p.append(1)
s.p[0] += 4
s.p[next()] = 9
s.b.q = 3
s.b.q += 1
s.b.list.append(5)
s.maybe![0] = 2
s.push(7)
bump(&s.p)
print(s.store, s.inner.q, s.inner.list)

// a chain through two computed properties: get b, get c, change, set c, set b
struct C { var vals: [Int] = [] }
struct B {
    var cStore = C()
    var c: C {
        get { cStore }
        set { print("set c"); cStore = newValue }
    }
}
struct A {
    var bStore = B()
    var b: B {
        get { bStore }
        set { print("set b"); bStore = newValue }
    }
}
var all = [A(), A()]
func pick() -> Int {
    print("pick")
    return 1
}
all[pick()].b.c.vals.append(7)
print(all[1].bStore.cStore.vals, all[0].bStore.cStore.vals)

// a class's computed property, from outside and from its own methods
class Box {
    var raw: [Int] = []
    var items: [Int] {
        get { raw }
        set { print("set items"); raw = newValue }
    }
    init() {}
    func add(_ x: Int) {
        items.append(x)
        self.items[0] += 1
    }
}
let box = Box()
box.add(5)
box.items.append(6)
print(box.raw)

// a stored property with observers: a change in place runs them
struct Tracker {
    var hits: [Int] = [] {
        willSet { print("will", newValue.count) }
        didSet {
            print("did", oldValue.count, hits.count)
            if hits.count > 2 { hits.removeFirst() }
        }
    }
    init() { hits.append(0) }
    mutating func hit(_ n: Int) {
        hits.append(n)
        hits[0] += 10
    }
}
var t = Tracker()
t.hit(1)
t.hit(2)
t.hits[1] = 5
print(t.hits)

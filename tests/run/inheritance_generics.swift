// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Generic classes in hierarchies (#346, step 7): a generic superclass with a concrete subclass
// (`IntBox: Box<Int>`), a generic subclass of a generic class (`Sub<T>: Box<T>`, with its
// parameters reordered in `Flip<A, B>: Pair<B, A>`), a generic subclass of a plain class, and the
// members, casts, conformances and printing of each.
protocol Describable {
    func describe() -> String
}

class Box<T: CustomStringConvertible>: Describable {
    var value: T
    init(value: T) { self.value = value }
    func get() -> T { value }
    func put(_ v: T) { value = v }
    func describe() -> String { "box(\(value))" }
    static func of(_ v: T) -> Box<T> { Box(value: v) }
}

class IntBox: Box<Int> {
    init() { super.init(value: 1) }
    override func get() -> Int { super.get() * 10 }
    override func put(_ v: Int) { super.put(v + 1) }
    override func describe() -> String { "intbox " + super.describe() }
    func twice() -> Int { value * 2 }
}

class Sub<T: CustomStringConvertible>: Box<T> {
    var extra: Int
    init(value: T, extra: Int) {
        self.extra = extra
        super.init(value: value)
    }
    override func describe() -> String { "sub(\(extra)) " + super.describe() }
}

class Deep: Sub<String> {
    init() { super.init(value: "deep", extra: 9) }
    override func get() -> String { "deep " + value }
}

class Maybe: Box<String> {
    var note: String? = nil
}

// the ancestors' members, typed with the subclass's arguments
let ib = IntBox()
let v = ib.value
let w: Int = v * 2 + ib.get()
print(w, ib.twice())
ib.put(7)
ib.value += 1
print(ib.value, ib.get())

// dispatch through the superclass type, in an array and in a generic function
let b: Box<Int> = copy ib
print(b.get(), b.describe())
let boxes: [Box<Int>] = [Box(value: 5), IntBox(), Sub(value: 7, extra: 1)]
for x in boxes {
    print(x.get(), x.describe())
}
func first<T: CustomStringConvertible>(_ b: Box<T>) -> T { b.get() }
let s = Sub(value: "hi", extra: 2)
print(first(copy s), s.describe())
let d = Deep()
print(first(copy d), d.describe())
func total<B: Box<Int>>(_ xs: [B]) -> Int { xs.reduce(0) { $0 + $1.get() } }
print(total([Box(value: 2), Box(value: 3)]), total([IntBox(), IntBox()]))
print(Box.of(2.5).get())

// casts
let any: AnyObject = Deep()
if let x = any as? Box<String> { print("a Box<String>:", x.get()) }
if any as? Box<Int> == nil { print("not a Box<Int>") }
print(any is Sub<String>, any is Deep, any is IntBox)
if let k = b as? IntBox { print("an IntBox:", k.twice()) }
print(b is Sub<Int>)

// a protocol adopted by the generic root
let ds: [any Describable] = [Box(value: true), copy ib, copy d]
for x in ds {
    print(x.describe())
}

// printing: the generic class's arguments, a concrete subclass's own name
print(Box(value: 2.5))
print(Sub(value: "z", extra: 0))
print(ib)
print(d)

let m = Maybe(value: "a")
m.note = "n"
m.value = "b"
print(m.get(), m.note ?? "none")

// a subclass reordering its superclass's parameters
class Pair<A, B> {
    var a: A
    var b: B
    init(a: A, b: B) { self.a = a; self.b = b }
    func first() -> A { a }
    func both() -> (A, B) { (a, b) }
}

class Flip<A, B>: Pair<B, A> {
    var extra: A
    init(x: A, y: B) {
        extra = copy x
        super.init(a: y, b: x)
    }
    override func first() -> B { a }
}

let f = Flip(x: 1, y: "s")
let fs: String = f.first()
let fn: Int = f.b + f.extra
print(fs, fn, f.a.count)
let p: Pair<String, Int> = f
print(p.first(), p.both())

// a generic subclass of a plain class
class Base {
    func name() -> String { "base" }
}

class Wrapper<T>: Base {
    var item: T
    init(item: T) { self.item = item }
    override func name() -> String { "wrapper" }
}

let bases: [Base] = [Base(), Wrapper(item: [1, 2]), Wrapper(item: "x")]
for x in borrow bases {
    print(x.name())
}
if let wr = bases[1] as? Wrapper<[Int]> { print(wr.item.count) }

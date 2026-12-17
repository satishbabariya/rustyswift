// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
import Boxes

// a library's generic hierarchy, used
let b: Box<Int> = makeBox()
print(b.get(), b.value)
let s = Box(value: "s")
print(unwrap(s))
let boxes: [Box<Int>] = [IntBox(), Box(value: 1)]
print(boxes.map { $0.get() })
if let i = boxes[0] as? IntBox { print("IntBox", i.value) }
print(boxes[1])

// and subclassed: with arguments, passing a parameter on, and below a generic subclass
class StrBox: Box<String> {
    override func get() -> String { "str " + value }
    override func describe() -> String { "strbox " + super.describe() }
}

class Labeled<T>: Box<T> {
    let label: String
    init(_ v: T, label: String) {
        self.label = label
        super.init(value: v)
    }
    override func describe() -> String { label }
    override func fetch() async -> T {
        print("fetching " + label)
        return await super.fetch()
    }
}

class Named: Pair<String, Int> {
    override func describe() -> String { "named " + super.describe() }
}

let strs: [Box<String>] = [StrBox(value: "a"), Labeled("b", label: "lab"), Named("c", 3), Box(value: "d")]
print(describeAll(copy strs))
print(strs.map { unwrap($0) })
let n = Named("n", 7)
print(n.same(7), n.second, n.get(), (n as Box<String>).describe())
let any: AnyObject = Labeled(2.5, label: "x")
if let l = any as? Box<Double> { print("a Box<Double>:", l.get(), l.describe()) }
print(Labeled(1, label: "y"))

// a library's generic and `async` methods of a generic class, and a client's override of the
// `async` one
print(await tags(copy strs))
print(await Labeled(4, label: "z").fetch(), makeBox().tag("t"), await makeBox().fetch())

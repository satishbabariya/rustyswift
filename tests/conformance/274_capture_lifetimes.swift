// Values captured by tasks and closures live until the end of their scope, as Swift's lexical
// lifetimes keep them: a `weak` reference or a `deinit` shows when the object goes away. Also a
// conditional expression whose branches are different classes of one class-constrained
// protocol, and an initializer that stores one parameter weakly and as `unowned`.

final class Resource {
    let name: String
    init(name: String) { self.name = name }
    deinit { print("deinit \(name)") }
}

final class Probe {
    weak var target: Resource?
    unowned var last: Resource
    init(_ r: Resource) {
        target = r
        last = r
    }
}

protocol Shape: AnyObject { func area() -> Int }
final class Square: Shape {
    let side: Int
    init(side: Int) { self.side = side }
    func area() -> Int { side * side }
}
final class Rect: Shape {
    let w: Int, h: Int
    init(w: Int, h: Int) { self.w = w; self.h = h }
    func area() -> Int { w * h }
}

func pick(_ wide: Bool) -> any Shape {
    wide ? Rect(w: 4, h: 2) : Square(side: 3)
}

func taskCapture() async {
    let probe = Probe(Resource(name: "probe"))
    print("probe:", probe.target == nil)
    var r: Resource? = Resource(name: "shared")
    let w = Probe(r!)
    let all = [r!]
    let t = Task { all.count }
    print("count:", await t.value)
    r = nil
    print("after task, alive:", w.target != nil, w.last.name)
    print("end of scope")
}

func closureCapture() {
    let held = Resource(name: "held")
    weak var watch = held
    let f = { held.name.count }
    print("closure:", f())
    print("still alive:", watch != nil)
}

func shapes() {
    var list: [any Shape] = []
    for i in 0..<4 {
        list.append(i % 2 == 0 ? Square(side: i) : Rect(w: i, h: 2))
    }
    let s: any Shape = list.count > 3 ? Square(side: 5) : Rect(w: 1, h: 1)
    print(list.map { $0.area() }, s.area(), pick(true).area(), pick(false).area())
}

await taskCapture()
closureCapture()
shapes()
print("done")

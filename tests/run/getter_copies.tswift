// A getter, subscript or method that returns a stored property of a borrowed `self` returns a
// copy of it, as in Swift (#348).
struct Inner { var name: String }
struct Box<T> {
    var value: T
    var get: T { value }
}
struct Pair {
    var a: String
    var b: String
    var names: [String]
    var inner: Inner
    var nick: String?
    var first: String { a }
    var pick: String { a.isEmpty ? b : a }
    var innerName: String { inner.name }
    var all: [String] { names }
    var maybe: String? { nick }
    var viaIf: String { if a.isEmpty { b } else { a } }
    var viaSwitch: String {
        switch a {
        case "x": b
        default: a
        }
    }
    subscript(i: Int) -> String { names[i] }
    subscript(k: Bool) -> String {
        if k { return a } else { return b }
    }
    mutating func take() -> String { a }
}
var p = Pair(a: "x", b: "y", names: ["n0", "n1"], inner: Inner(name: "in"), nick: "nk")
print(p.first, p.pick, p.innerName, p.all, p.maybe!, p.viaIf, p.viaSwitch, p[1], p[true], p.take())
print(Box(value: "v").get)

// `any P` heterogeneous collections: arrays and dictionaries of existentials, existential
// results, mutating requirements called through an existential, sorting in place.
protocol Drawable {
    var name: String { get }
    func draw() -> String
    func scaled(by k: Int) -> any Drawable
    mutating func nudge()
}

struct Circle: Drawable {
    var r: Int
    var name: String { "circle" }
    func draw() -> String { "O(r=\(r))" }
    func scaled(by k: Int) -> any Drawable { Circle(r: r * k) }
    mutating func nudge() { r += 1 }
}

struct Line: Drawable {
    var len: Int
    var name: String { "line" }
    func draw() -> String { String(repeating: "-", count: len) }
    func scaled(by k: Int) -> any Drawable { Line(len: len * k) }
    mutating func nudge() { len -= 1 }
}

struct Label: Drawable {
    var text: String
    var name: String { "label:" + text }
    func draw() -> String { "\"\(text)\"" }
    func scaled(by k: Int) -> any Drawable { Label(text: text.uppercased()) }
    mutating func nudge() { text += "!" }
}

func make(_ kind: String, _ n: Int) -> any Drawable {
    switch kind {
    case "circle": return Circle(r: n)
    case "line": return Line(len: n)
    default: return Label(text: kind)
    }
}

func render(_ items: borrowing [any Drawable]) -> String {
    items.map { $0.draw() }.joined(separator: " ")
}

var scene: [any Drawable] = [Circle(r: 1), Line(len: 3), Label(text: "hi")]
scene.append(make("circle", 5))
scene.append(make("abc", 0))
print(render(scene))
print(scene.count, scene.map { $0.name })
for i in 0..<scene.count {
    scene[i].nudge()
}
print(render(scene))
let big = scene.map { $0.scaled(by: 2) }
print(render(big))
scene.sort { $0.draw() < $1.draw() }
print(scene.map { $0.name })
scene.removeAll { $0.name.hasPrefix("label") }
print(render(scene))

var byKey: [String: any Drawable] = [:]
byKey["a"] = Line(len: 2)
byKey["b"] = Circle(r: 9)
print(byKey["a"]!.draw(), byKey["b"]!.draw(), byKey["z"] == nil)
let maybe: (any Drawable)? = make("line", 4)
print(maybe?.draw() ?? "none")

// Metatype elements in closures (#553): `types.map { $0.init() }` needs no annotation.
class Shape {
    class func sides() -> Int { 0 }
    required init() {}
    class var label: String { "shape" }
}
class Triangle: Shape {
    override class func sides() -> Int { 3 }
    override class var label: String { "triangle" }
}
let types: [Shape.Type] = [Shape.self, Triangle.self]
let made = types.map { $0.init() }
print(made.map { "\(type(of: $0))" })
print(types.map { $0.sides() }, types.map { $0.label })
let labels = types.map({ t in t.label })
print(labels, types.filter { $0.sides() > 1 }.map { $0.label })
for t in types where t.sides() > 0 { print(t.label) }
print(types.first!.label, types.contains { $0 == Triangle.self })
types.forEach { print($0.label, type(of: $0.init())) }
print(types.compactMap { $0.sides() > 0 ? $0.init() : nil }.count)
print(types.reduce(0) { $0 + $1.sides() })
print(types.sorted { $0.sides() > $1.sides() }.map { $0.label })
print(types.first { $0.sides() == 3 }!.label)
let reg: [String: Shape.Type] = ["t": Triangle.self]
print(reg["t"]!.init() is Triangle, reg.mapValues { $0.label })
for t in types { print(type(of: t.init())) }

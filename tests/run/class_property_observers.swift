// willSet/didSet on the stored properties of a class
final class Counter {
    var count = 0 {
        willSet { log.append("will \(count)->\(newValue)") }
        didSet {
            if count > 3 { count = 3 }   // stores without running the observers again
            log.append("did \(oldValue)->\(count)")
        }
    }
    var log: [String] = []
    init(start: Int) { count = start }   // initializers do not run the observers
}
let c = Counter(start: 1)
c.count += 1
c.count = 10
print(c.count, c.log)
class Shape {
    var name: String {
        didSet(previous) { renames.append("\(previous)>\(name)") }
    }
    var renames: [String] = []
    var scale: Double = 1 {
        willSet(next) { if next < 0 { print("negative scale", next) } }
    }
    init(name: String) { self.name = name }
    func describe() -> String { "\(name)x\(scale)" }
}
class Circle: Shape {
    var radius = 1.0 { didSet { print("radius", oldValue, "->", radius) } }
    override func describe() -> String { "circle r=\(radius) " + super.describe() }
}
let s = Circle(name: "c")
s.name = "c2"
s.name = "c3"
s.scale = -2
s.radius = 4
print(s.renames, s.describe())
let shapes: [Shape] = [s, Shape(name: "sq")]
for sh in shapes { sh.scale *= 2 }
print(shapes.map { $0.describe() })
// try? over a chain whose receiver throws
let rs: [Result<Int, Error>] = [.success(4), .success(10)]
let total = try? rs.map { try $0.get() }.reduce(0, +)
print(total ?? -1)

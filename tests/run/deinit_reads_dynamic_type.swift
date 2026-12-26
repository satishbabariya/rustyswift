class Node {
    let id: Int
    class var tag: String { "node" }
    init(id: Int) { self.id = id }
    deinit { print("deinit \(type(of: self)) \(Self.tag) \(id)") }
}
class Leaf: Node {
    override class var tag: String { "leaf" }
    deinit { print("leaf deinit \(id) \(Self.tag)") }
}
do { _ = Node(id: 1); let l = Leaf(id: 2); print(type(of: l).tag) }
print("end")
class Vehicle {
    let wheels: Int
    var speed = 0.0
    class var kind: String { "vehicle" }
    init(wheels: Int) { self.wheels = wheels }
    convenience init() { self.init(wheels: 4) }
    func describe() -> String { "\(Self.kind) with \(wheels) wheels at \(speed)" }
    func accelerate(by d: Double) { speed += d }
    deinit { print("bye \(Self.kind) \(type(of: self))") }
}
class Bike: Vehicle {
    override class var kind: String { "bike" }
    init() { super.init(wheels: 2) }
    override func accelerate(by d: Double) { super.accelerate(by: min(d, 10)) }
}
final class EBike: Bike {
    var battery = 100
    override class var kind: String { "ebike" }
    override func accelerate(by d: Double) { battery -= 5; super.accelerate(by: d * 2) }
    override func describe() -> String { super.describe() + " battery \(battery)%" }
    deinit { print("ebike battery \(battery) \(Self.kind)") }
}
do {
    var fleet: [Vehicle] = [Vehicle(), Bike(), EBike()]
    for v in fleet { v.accelerate(by: 8) }
    for v in fleet { print(v.describe()) }
    fleet.removeAll()
    print("fleet gone")
}

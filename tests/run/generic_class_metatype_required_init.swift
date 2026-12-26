class Vehicle: CustomStringConvertible {
    class var wheels: Int { 0 }
    static var made = 0
    let id: Int; var speed = 0.0
    required init() { Vehicle.made += 1; id = Vehicle.made }
    var description: String { "\(type(of: self))#\(id) wheels=\(Self.wheels) speed=\(speed)" }
    func accelerate(by d: Double) { speed = min(speed + d, maxSpeed) }
    var maxSpeed: Double { 10 }
    static func make<V: Vehicle>(_ t: V.Type, count: Int) -> [V] { (0..<count).map { _ in t.init() } }
}
class Bike: Vehicle { override class var wheels: Int { 2 } }
class Car: Vehicle { override class var wheels: Int { 4 }; override var maxSpeed: Double { 50 }
    var passengers: [String] = []
    func board(_ p: String...) { passengers += p } }
let fleet: [Vehicle] = Vehicle.make(Bike.self, count: 2) + Vehicle.make(Car.self, count: 1)
fleet.forEach { $0.accelerate(by: 30) }
fleet.forEach { print($0) }
if let car = fleet.last as? Car { car.board("ann", "bob"); print(car.passengers.count, Car.wheels, Vehicle.made) }
let fast = fleet.filter { $0.speed > 20 }.map { String(describing: $0).prefix(5) }
print(fast, fleet.map { type(of: $0).wheels })
class Machine { class var wheels: Int { 0 }; required init() {}; func name() -> String { "v" } }
class Cycle: Machine { override class var wheels: Int { 2 }; override func name() -> String { "bike" } }
func make(_ t: Machine.Type, _ n: Int) -> [Machine] { (0..<n).map { _ in t.init() } }
let kinds: [Machine.Type] = [Cycle.self, Machine.self]
print(kinds.flatMap { make($0, 2) }.map { $0.name() }, kinds.map { $0.wheels })
func makeG<V: Machine>(_ t: V.Type) -> V { t.init() }
print(makeG(Cycle.self).name())

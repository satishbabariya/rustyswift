// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Vehicle {
    let wheels: Int
    var name: String
    required init(wheels: Int) {
        self.wheels = wheels
        self.name = "vehicle"
    }
    init(name: String) {
        self.wheels = 0
        self.name = name
    }
    convenience init() {
        self.init(wheels: 4)
        name = "car"
    }
    func describe() -> String { "\(name) on \(wheels) wheels" }
}

class Bike: Vehicle {
    var gears = 21
    override func describe() -> String { "bike: " + super.describe() + ", \(gears) gears" }
}

class Truck: Vehicle {
    let load: Int
    required init(wheels: Int) {
        load = 10
        super.init(wheels: wheels)
        name = "truck"
    }
    override init(name: String) {
        load = 0
        super.init(name: name)
    }
}

final class Tandem: Bike {
    init(riders: Int) {
        super.init(wheels: 2)
        gears = riders * 7
    }
    required init(wheels: Int) {
        super.init(wheels: wheels)
    }
}

class Counter {
    var count = 0
    func tick() -> Int { count += 1; return count }
}

final class Twice: Counter {
    var step = 2
    override init() {
        step = 3
    }
    override func tick() -> Int { count += step; return count }
}

print(Bike(wheels: 2).describe())
print(Bike(name: "bmx").describe())
print(Bike().describe())
print(Truck().describe())
print(Truck(name: "pickup").describe())
print(Tandem(riders: 2).describe())
let t = Twice()
print(t.tick(), t.tick())
let c: Counter = Counter()
print(c.tick())

final class EventLog {
    private(set) var entries: [String] = []
    func add(_ s: String) { entries.append(s) }
}

enum Dispatch {
    case assigned(String)
    case rejected(String)
}

/// One floor's call panel; it refers back to its building without owning it.
final class Panel {
    unowned let building: Building
    let floor: Int
    let log: EventLog
    private(set) var presses = 0

    init(building: Building, floor: Int) {
        self.building = building
        self.floor = floor
        self.log = building.log
    }

    func press() -> String {
        presses += 1
        return "\(building.name)#\(floor)"
    }

    deinit { log.add("free panel \(floor) (\(presses) presses)") }
}

final class Building: CarDelegate {
    let name: String
    let floors: Int
    let log: EventLog
    private(set) var cars: [Car] = []
    private(set) var arrivals: [Int: Int] = [:]
    lazy var panels: [Panel] = (0..<floors).map { Panel(building: self, floor: $0) }

    init(name: String, floors: Int, log: EventLog) {
        self.name = name
        self.floors = floors
        self.log = log
    }

    deinit {
        log.add("free building \(name)")
    }

    private(set) var milestones: [String] = []

    @discardableResult
    func addCar(_ car: Car) -> Car {
        car.delegate = self
        car.onTrip = { [weak self] c in
            guard let self else { return }
            if c.trips == 2 { self.milestones.append("\(c.id) made 2 trips by \(self.name)") }
        }
        cars.append(car)
        return car
    }

    subscript(id: String) -> Car? {
        cars.first { $0.id == id }
    }

    var freight: [FreightCar] {
        var out: [FreightCar] = []
        for case let f as FreightCar in cars { out.append(f) }
        return out
    }

    func dispatch(_ r: Request) -> Dispatch {
        guard (0..<floors).contains(r.from), (0..<floors).contains(r.to) else {
            return .rejected("no floor \(max(r.from, r.to))")
        }
        guard r.from != r.to else { return .rejected("already there") }
        let label = panels[r.from].press()
        let best = cars
            .filter { $0.state != .outOfService && $0.canTake(r.person) }
            .min { a, b in
                let (ca, cb) = (a.cost(for: r), b.cost(for: r))
                return ca != cb ? ca < cb : a.id < b.id
            }
        guard let car = best else { return .rejected("no car fits at \(label)") }
        car.accept(r)
        log.add("dispatch \(r.person.name) -> \(car.id)")
        return .assigned(car.id)
    }

    var busy: Bool {
        cars.contains { car in
            if case .outOfService = car.state { return false }
            if case .idle = car.state { return car.load > 0 }
            return true
        }
    }

    func step() {
        for car in cars { car.step() }
    }

    func removeRetired() {
        cars.removeAll { $0.state == .outOfService }
    }

    // MARK: CarDelegate

    func car(_ car: Car, arrivedAt floor: Int) {
        arrivals[floor, default: 0] += 1
    }

    func car(_ car: Car, changedFrom old: CarState, to new: CarState) {
        if case .doorsOpen(_, 1) = new {
            log.add("\(car.id) doors open at \(car.floor)")
        } else if new == .outOfService {
            log.add("\(car.id) retired")
        }
    }
}

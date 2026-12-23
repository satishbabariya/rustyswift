@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>

    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        self.value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }

    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
}

struct Person {
    let name: String
    let weight: Int
    var cargo = false
}

struct Request {
    let person: Person
    let from: Int
    let to: Int
}

enum CarState: Equatable, CustomStringConvertible {
    case idle(at: Int)
    case moving(from: Int, to: Int)
    case doorsOpen(at: Int, ticks: Int)
    case outOfService

    var description: String {
        switch self {
        case .idle(let f): return "idle@\(f)"
        case let .moving(from, to): return "moving \(from)->\(to)"
        case let .doorsOpen(f, t): return "open@\(f)(\(t))"
        case .outOfService: return "out of service"
        }
    }
}

protocol CarDelegate: AnyObject {
    func car(_ car: Car, arrivedAt floor: Int)
    func car(_ car: Car, changedFrom old: CarState, to new: CarState)
}

class Car {
    nonisolated(unsafe) static var built = 0

    let id: String
    let capacity: Int
    weak var delegate: CarDelegate?
    var riders: [Person] = []
    private(set) var stops: [Int] = []
    var pending: [Request] = []
    private(set) var moved = 0
    var onTrip: ((Car) -> Void)?
    var trips = 0 {
        willSet { lastTrips = trips }
        didSet {
            if trips % 2 == 0 { serviceCountdown -= 2 }
            onTrip?(self)
        }
    }
    private(set) var lastTrips = 0
    @Clamped(0...5) var serviceCountdown = 5

    var state: CarState = .idle(at: 0) {
        didSet {
            if oldValue != state { delegate?.car(self, changedFrom: oldValue, to: state) }
        }
    }

    init(id: String, capacity: Int) {
        self.id = id
        self.capacity = capacity
        Car.built += 1
    }

    deinit {
        print("car \(id) dismantled after \(moved) floors")
    }

    var kind: String { "car" }
    var summary: String { "\(kind) \(id) x\(capacity)" }
    var floor: Int {
        switch state {
        case .idle(let f), .doorsOpen(let f, _): return f
        case .moving(let from, _): return from
        case .outOfService: return 0
        }
    }
    var needsService: Bool { serviceCountdown <= 3 }
    var load: Int { riders.count + pending.count }

    func canTake(_ p: Person) -> Bool {
        load < capacity && !p.cargo
    }

    func cost(for r: Request) -> Int {
        abs(floor - r.from) + load * 2
    }

    func accept(_ r: Request) {
        pending.append(r)
        addStop(r.from)
    }

    func addStop(_ f: Int) {
        if !stops.contains(f) { stops.append(f) }
    }

    func retire() { state = .outOfService }

    /// One tick of the state machine.
    func step() {
        switch state {
        case .outOfService:
            return
        case .idle(let f):
            if let next = stops.first {
                state = next == f ? .doorsOpen(at: f, ticks: 1) : .moving(from: f, to: next)
            }
        case let .moving(from, to):
            let next = from + (to > from ? 1 : -1)
            moved += 1
            state = next == to ? .doorsOpen(at: to, ticks: 1) : .moving(from: next, to: to)
        case let .doorsOpen(f, ticks):
            if ticks == 1 { exchange(at: f) }
            if ticks >= 2 {
                state = .idle(at: f)
            } else {
                state = .doorsOpen(at: f, ticks: ticks + 1)
            }
        }
    }

    private func exchange(at f: Int) {
        stops.removeAll { $0 == f }
        var stay: [Person] = []
        for p in riders {
            if destination(of: p) == f {
                trips += 1
                delegate?.car(self, arrivedAt: f)
            } else {
                stay.append(p)
            }
        }
        riders = stay
        let boarding = pending.filter { $0.from == f }
        pending.removeAll { $0.from == f }
        for r in boarding {
            riders.append(r.person)
            destinations[r.person.name] = r.to
            addStop(r.to)
        }
    }

    private var destinations: [String: Int] = [:]

    private func destination(of p: Person) -> Int? { destinations[p.name] }

    func report() -> String {
        "\(id): \(state), moved \(moved), trips \(trips), service in \(serviceCountdown)"
    }
}

final class PassengerCar: Car {
    override var kind: String { "passenger" }

    class func express(_ id: String) -> PassengerCar {
        let car = PassengerCar(id: id, capacity: 1)
        car.addStop(0)
        return car
    }
}

final class FreightCar: Car {
    let maxWeight: Int

    init(id: String, capacity: Int, maxWeight: Int) {
        self.maxWeight = maxWeight
        super.init(id: id, capacity: capacity)
    }

    override var kind: String { "freight" }

    override func canTake(_ p: Person) -> Bool {
        load < capacity && p.weight <= maxWeight
    }

    /// Freight cars are slow to reach: every floor counts double.
    override func cost(for r: Request) -> Int {
        super.cost(for: r) * 2 + (r.person.cargo ? -100 : 0)
    }

    override func report() -> String {
        super.report() + " (max \(maxWeight)kg)"
    }
}

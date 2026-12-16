// An elevator simulation: requests arrive at given ticks, the car follows the SCAN policy
// (keep going while there are stops ahead, then reverse), passengers board and alight, and
// per-passenger wait and ride times are summarised at the end.
// Ownership: arrays iterated and then used again are looped over as `copy` (valid Swift 5.9+).
enum Direction: String {
    case up, down, idle
}

struct Passenger {
    let id: Int
    let arrives: Int
    let from: Int
    let to: Int
    var boardedAt: Int? = nil
    var leftAt: Int? = nil
}

struct Elevator {
    var floor = 0
    var direction = Direction.idle
    var riders: [Int] = []
    let capacity: Int
}

struct Simulation {
    var car: Elevator
    var passengers: [Passenger]
    var tick = 0
    var trace: [String] = []

    init(capacity: Int, passengers: [Passenger]) {
        car = Elevator(capacity: capacity)
        self.passengers = passengers
    }

    var waiting: [Int] {
        passengers.indices.filter { passengers[$0].arrives <= tick && passengers[$0].boardedAt == nil }
    }

    var stops: [Int] {
        let pickups = waiting.map { passengers[$0].from }
        let dropoffs = car.riders.map { passengers[$0].to }
        return Array(Set(pickups + dropoffs)).sorted()
    }

    var finished: Bool {
        passengers.allSatisfy { $0.leftAt != nil }
    }

    mutating func step() {
        var events: [String] = []
        // alight
        let leaving = car.riders.filter { passengers[$0].to == car.floor }
        for i in copy leaving {
            passengers[i].leftAt = tick
            events.append("-\(passengers[i].id)")
        }
        car.riders.removeAll { leaving.contains($0) }
        // board (in arrival order, respecting capacity)
        for i in waiting where passengers[i].from == car.floor {
            if car.riders.count == car.capacity {
                events.append("full")
                break
            }
            passengers[i].boardedAt = tick
            car.riders.append(i)
            events.append("+\(passengers[i].id)")
        }
        // choose direction
        let s = stops
        let above = s.contains { $0 > car.floor }
        let below = s.contains { $0 < car.floor }
        switch car.direction {
        case .up where !above:
            car.direction = below ? .down : .idle
        case .down where !below:
            car.direction = above ? .up : .idle
        case .idle:
            car.direction = above ? .up : (below ? .down : .idle)
        default:
            break
        }
        if !events.isEmpty {
            trace.append("t\(tick) f\(car.floor) " + events.joined(separator: " ") + " -> \(car.direction.rawValue)")
        }
        switch car.direction {
        case .up: car.floor += 1
        case .down: car.floor -= 1
        case .idle: break
        }
        tick += 1
    }

    mutating func run(limit: Int) {
        while !finished && tick < limit {
            step()
        }
    }
}

var sim = Simulation(capacity: 2, passengers: [
    Passenger(id: 1, arrives: 0, from: 0, to: 5),
    Passenger(id: 2, arrives: 0, from: 0, to: 3),
    Passenger(id: 3, arrives: 0, from: 0, to: 2),
    Passenger(id: 4, arrives: 2, from: 4, to: 1),
    Passenger(id: 5, arrives: 3, from: 3, to: 6),
    Passenger(id: 6, arrives: 9, from: 6, to: 0),
])
sim.run(limit: 100)
for line in sim.trace {
    print(line)
}
print("finished at tick \(sim.tick), car at floor \(sim.car.floor), \(sim.car.direction)")
let everyone = sim.passengers
for p in copy everyone {
    let wait = p.boardedAt! - p.arrives
    let ride = p.leftAt! - p.boardedAt!
    print("passenger \(p.id): \(p.from)->\(p.to) waited \(wait) rode \(ride)")
}
let waits = everyone.map { $0.boardedAt! - $0.arrives }
print("max wait \(waits.max()!), total \(waits.reduce(0, +))")

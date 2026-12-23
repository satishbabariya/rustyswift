// A building with elevators: a class hierarchy with overrides, a weak delegate, unowned back
// references, deinit, property observers, a property wrapper and a state machine per car.

func runDay(log: EventLog) {
    let building = Building(name: "Tower", floors: 8, log: log)
    let a = building.addCar(PassengerCar(id: "A", capacity: 4))
    let b = building.addCar(FreightCar(id: "F", capacity: 2, maxWeight: 900))
    let c = building.addCar(PassengerCar(id: "B", capacity: 2))
    print("cars: \(building.cars.map { $0.summary })")

    let requests: [Request] = [
        Request(person: Person(name: "ana", weight: 60), from: 0, to: 5),
        Request(person: Person(name: "bo", weight: 85), from: 0, to: 3),
        Request(person: Person(name: "cy", weight: 70), from: 4, to: 0),
        Request(person: Person(name: "dee", weight: 400, cargo: true), from: 1, to: 7),
        Request(person: Person(name: "eli", weight: 55), from: 7, to: 2),
        Request(person: Person(name: "fay", weight: 600, cargo: true), from: 2, to: 6),
        Request(person: Person(name: "gus", weight: 75), from: 6, to: 6),
        Request(person: Person(name: "hal", weight: 90), from: 3, to: 12),
    ]
    for r in requests {
        switch building.dispatch(r) {
        case .assigned(let car):
            print("\(r.person.name): \(r.from)->\(r.to) car \(car)")
        case .rejected(let why):
            print("\(r.person.name): rejected (\(why))")
        }
    }

    var tick = 0
    while building.busy && tick < 40 {
        building.step()
        tick += 1
    }
    print("idle after \(tick) ticks")
    for car in building.cars {
        print(car.report())
    }
    print("trips by floor:", building.arrivals.sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" }.joined(separator: " "))
    print("maintenance due:", building.cars.filter { $0.needsService }.map(\.id))
    print("milestones:", building.milestones)
    if let car = building["B"], let p = car as? PassengerCar {
        print("B is a \(p.kind) car, last trips \(p.lastTrips)")
    }
    print("freight:", building.freight.map { "\($0.id) \($0.maxWeight)kg" })
    print("no car Z:", building["Z"] == nil)
    let express = building.addCar(PassengerCar.express("X"))
    building.step()
    building.step()
    print("express:", express.report(), express is FreightCar)

    b.retire()
    building.removeRetired()
    print("after retiring:", building.cars.map(\.id))
    _ = a
    _ = c
}

let log = EventLog()
runDay(log: log)
print("== log (\(log.entries.count) entries)")
for line in log.entries.suffix(6) { print(line) }
print("freed:", log.entries.filter { $0.hasPrefix("free") })
print("cars ever built:", Car.built)

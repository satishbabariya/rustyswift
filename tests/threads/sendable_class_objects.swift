// `Sendable` class objects used as `AnyObject`, as an `any P` of a class-constrained protocol
// that does not refine `Sendable`, and thrown as errors, by tasks on other workers: each task gets
// the `Sendable` object (an `Arc`) and wraps it where it needs a class object.

protocol Labeled: AnyObject {
    var label: String { get }
}

final class Sensor: Labeled, Sendable {
    let id: Int
    let label: String
    init(id: Int) {
        self.id = id
        label = "sensor\(id)"
    }
}

final class Overheat: Error, Sendable {
    let sensor: Int
    init(sensor: Int) { self.sensor = sensor }
}

func read(_ s: Sensor) throws -> Int {
    if s.id % 5 == 0 { throw Overheat(sensor: s.id) }
    return s.id * 3
}

func run() async -> [String] {
    let sensors = (1...20).map { Sensor(id: $0) }
    let results = await withTaskGroup(of: String.self) { group in
        for s in sensors {
            group.addTask {
                let object: AnyObject = s
                let labeled: any Labeled = s
                let same = object === s && (object as? Sensor)?.id == s.id
                do {
                    let v = try read(s)
                    return "\(labeled.label)=\(v) \(same)"
                } catch let e as Overheat {
                    return "\(labeled.label) overheat \(e.sensor) \(same)"
                } catch {
                    return "other"
                }
            }
        }
        var out: [String] = []
        for await r in group { out.append(r) }
        return out.sorted()
    }
    weak var watch: AnyObject? = sensors[0]
    let objects: [AnyObject] = sensors.map { $0 as AnyObject }
    let ids = await Task.detached { sensors.filter { $0.id % 2 == 0 }.count }.value
    return results + ["even \(ids)", "watched \(watch != nil)", "objects \(objects.count)"]
}

for line in await run() { print(line) }

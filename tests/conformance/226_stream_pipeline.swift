// Ownership: `copy` (valid Swift 5.9+) passes copies of values that are used again.
// A streaming pipeline: a callback-based sensor API is wrapped in an `AsyncStream`, a stage
// filters and converts the readings into a second stream, and the consumer aggregates them.
// A one-shot callback API is bridged with `withCheckedThrowingContinuation`.
struct Reading {
    let sensor: String
    let celsius: Int
}

final class SensorHub {
    let readings: [Reading]

    init(_ readings: [Reading]) {
        self.readings = readings
    }

    /// calls `onReading` for each reading, then `onDone`
    func start(onReading: (Reading) -> Void, onDone: () -> Void) {
        for r in readings {
            onReading(r)
        }
        onDone()
    }

    /// calls back once with the calibration offset, or with an error for an unknown sensor
    func calibration(for sensor: String, completion: (Int?, String?) -> Void) {
        switch sensor {
        case "north": completion(1, nil)
        case "south": completion(-2, nil)
        default: completion(nil, "unknown sensor \(sensor)")
        }
    }
}

enum HubError: Error, CustomStringConvertible {
    case failed(String)

    var description: String {
        switch self {
        case .failed(let why): return "\(why)"
        }
    }
}

func readings(from hub: SensorHub) -> AsyncStream<Reading> {
    AsyncStream { continuation in
        hub.start(onReading: { continuation.yield($0) }, onDone: { continuation.finish() })
    }
}

func offset(_ hub: SensorHub, _ sensor: String) async throws -> Int {
    try await withCheckedThrowingContinuation { continuation in
        hub.calibration(for: sensor) { value, error in
            if let value = value {
                continuation.resume(returning: value)
            } else {
                continuation.resume(throwing: HubError.failed(error ?? "?"))
            }
        }
    }
}

func fahrenheit(_ input: AsyncStream<Reading>, sensor: String, offset: Int) -> AsyncStream<Int> {
    let (output, continuation) = AsyncStream.makeStream(of: Int.self)
    Task {
        for await r in input where r.sensor == sensor {
            continuation.yield((r.celsius + offset) * 9 / 5 + 32)
        }
        continuation.finish()
    }
    return output
}

func report(_ hub: SensorHub, _ sensor: String) async -> String {
    do {
        let off = try await offset(copy hub, copy sensor)
        var values: [Int] = []
        for await f in fahrenheit(readings(from: hub), sensor: copy sensor, offset: off) {
            values.append(f)
        }
        guard !values.isEmpty else { return "\(sensor): no readings" }
        let avg = values.reduce(0, +) / values.count
        return "\(sensor): \(values) avg \(avg) max \(values.max()!)"
    } catch {
        return "\(sensor): \(error)"
    }
}

func makeHub() -> SensorHub {
    SensorHub([
        Reading(sensor: "north", celsius: 19),
        Reading(sensor: "south", celsius: 30),
        Reading(sensor: "north", celsius: 24),
        Reading(sensor: "south", celsius: 27),
        Reading(sensor: "north", celsius: 9),
    ])
}

for sensor in ["north", "south", "east"] {
    print(await report(makeHub(), sensor))
}

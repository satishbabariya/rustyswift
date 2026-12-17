// Ownership: strings printed after a call are passed as `copy` (valid Swift 5.9+).
// Throwing and failable initializers on structs and classes, try? flattening, try! on success,
// and an error type with a computed description.
enum UnitError: Error, CustomStringConvertible {
    case unknownUnit(String)
    case negative(Double)

    var description: String {
        switch self {
        case .unknownUnit(let u): return "unknown unit '\(u)'"
        case .negative(let v): return "negative length \(v)"
        }
    }
}

struct Length {
    let meters: Double

    init(_ value: Double, unit: String) throws {
        guard value >= 0 else {
            throw UnitError.negative(value)
        }
        switch unit {
        case "m": meters = value
        case "cm": meters = value / 100
        case "km": meters = value * 1000
        default: throw UnitError.unknownUnit(unit)
        }
    }

    init?(parsing text: String) {
        let parts = text.split(separator: " ")
        guard parts.count == 2, let v = Double(String(parts[0])) else {
            return nil
        }
        guard let l = try? Length(v, unit: String(parts[1])) else {
            return nil
        }
        self = l
    }
}

final class Sensor {
    let name: String
    var readings: [Int]

    init(name: String, readings: [Int]) throws {
        if readings.isEmpty {
            throw UnitError.unknownUnit(name)
        }
        self.name = name
        self.readings = readings
    }

    convenience init(name: String) throws {
        try self.init(name: name, readings: [0])
    }

    var average: Int { readings.reduce(0, +) / readings.count }
}

let specs: [(Double, String)] = [(2.5, "km"), (250, "cm"), (-1, "m"), (3, "ft")]
for (v, u) in specs {
    do {
        let l = try Length(v, unit: copy u)
        print("\(v) \(u) = \(l.meters) m")
    } catch {
        print("error: \(error)")
    }
}
for text in ["12 m", "5 km", "x m", "7", "4 mi", "1 cm"] {
    if let l = Length(parsing: copy text) {
        print(text, "->", l.meters)
    } else {
        print(text, "-> invalid")
    }
}
let s1 = try? Sensor(name: "t1", readings: [3, 4, 8])
let s2 = try? Sensor(name: "t2", readings: [])
print(s1?.average ?? -1, s2?.average ?? -1, s2 == nil)
let s3 = try! Sensor(name: "t3")
s3.readings.append(10)
print(s3.name, s3.readings, s3.average)

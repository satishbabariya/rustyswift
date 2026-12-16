import Geometry

func totalArea(_ shapes: [Shape]) -> Int {
    shapes.map { $0.area }.reduce(0, +)
}

// A type of the app that conforms to the library's protocol.
struct Ruler: Measurable {
    func measure() -> Int { 30 }
}

// A class of the app that conforms to the library's protocol: `[any Measurable]` holding it,
// a library struct and an app struct can be copied and mapped.
final class Tape: Measurable {
    var length: Int
    init(length: Int) { self.length = length }
    func measure() -> Int { length }
}

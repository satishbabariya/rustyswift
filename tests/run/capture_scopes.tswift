// #176: `if let s` after `[weak s]` shadows the weak capture only inside the `if`
final class Sensor {
    var reading = 21
}
func makeReader(_ s: Sensor) -> () -> Int {
    return { [weak s] in
        var total = 0
        if let s {
            total += s.reading
        }
        if s == nil { return -1 }
        return total + (s?.reading ?? 0)
    }
}
func makeGuarded(_ s: Sensor) -> () -> Int {
    return { [weak s] in
        guard let s else { return -1 }
        return s.reading * 2
    }
}
let sensor = Sensor()
print(makeReader(copy sensor)(), makeGuarded(copy sensor)())
var gone: Sensor? = Sensor()
let orphan = makeReader(gone!)
gone = nil
print(orphan())

// #177: a struct holding a closure can be captured by a nested stored closure
struct Handler {
    let name: String
    let run: (Int) -> Int
}
enum Step {
    case apply((Int) -> Int)
    case stop
}
func compose(_ h: Handler) -> (Int) -> (Int) -> String {
    return { a in
        return { b in "\(h.name): \(h.run(a) + b)" }
    }
}
func stepper(_ s: Step) -> (Int) -> () -> Int {
    return { x in
        return {
            switch s {
            case .apply(let f): return f(x)
            case .stop: return x
            }
        }
    }
}
let f = compose(Handler(name: "double", run: { $0 * 2 }))
print(f(3)(4), f(10)(1))
print(stepper(.apply { $0 + 100 })(1)(), stepper(.stop)(5)())

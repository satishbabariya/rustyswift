// Capture lists: `[x]` snapshots a value when the closure is created, and `[weak obj]` does
// not keep an object alive.
// Ownership: the optional is force-unwrapped from a `copy` so the variable keeps its object
// (valid Swift 5.9+). Closures that would observe later changes to a plain capture are left
// out: rustyswift closures do not share captured variables (documented difference).
final class Sensor {
    let name: String
    var reading = 0
    init(name: String) { self.name = name }
    deinit { print("sensor \(name) released") }
}

var level = 1
let snapshot = { [level] in "snapshot sees \(level)" }
level = 5
print(snapshot())

var counter = 0
let bump = { counter += 1 }
bump()
bump()
print("counter after two bumps: \(counter)")

func makeReader(_ s: Sensor) -> () -> String {
    return { [weak s] in
        guard let s = s else { return "sensor gone" }
        return "\(s.name)=\(s.reading)"
    }
}

var sensor: Sensor? = Sensor(name: "t1")
let read = makeReader((copy sensor)!)
sensor!.reading = 21
print(read())
sensor = nil
print(read())

var multipliers: [() -> Int] = []
for i in 1...3 {
    multipliers.append({ [i] in i * 10 })
}
print(multipliers.map { $0() })

var base = 100
let addBase = { [base] (x: Int) -> Int in x + base }
base = 0
print(addBase(5), base)

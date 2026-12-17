// Ownership: a dictionary subscript takes its key by value in rustyswift, so the key is passed as `copy name` (valid Swift 5.9+).
// Escaping closures stored in arrays and dictionaries, registered through functions,
// invoked later in order, and closures returned from functions that capture their arguments.
struct EventBus {
    var handlers: [String: [(Int) -> String]] = [:]

    mutating func on(_ name: String, _ h: @escaping (Int) -> String) {
        handlers[name, default: []].append(h)
    }

    func emit(_ name: String, _ value: Int) -> [String] {
        guard let hs = handlers[copy name] else { return ["no handlers for \(name)"] }
        return hs.map { $0(value) }
    }
}

func makeMultiplier(_ k: Int) -> (Int) -> Int {
    return { $0 * k }
}

func makeLabeler(prefix: String) -> (Int) -> String {
    { "\(prefix)\($0)" }
}

var bus = EventBus()
bus.on("tick") { "tick \($0)" }
bus.on("tick") { v in v % 2 == 0 ? "even" : "odd" }
let label = makeLabeler(prefix: "#")
bus.on("save", label)
print(bus.emit("tick", 3))
print(bus.emit("save", 42), bus.emit("load", 0))

var pipeline: [(Int) -> Int] = []
for k in 1...3 {
    pipeline.append(makeMultiplier(k))
}
pipeline.append { $0 - 1 }
print(pipeline.reduce(5) { acc, f in f(acc) })
print(pipeline.map { $0(10) })
let table: [String: (Int, Int) -> Int] = ["add": { $0 + $1 }, "sub": { $0 - $1 }, "max": { max($0, $1) }]
for op in table.keys.sorted() {
    print(op, table[op]!(7, 9))
}
var deferred: [() -> String] = []
for word in ["a", "b", "c"] {
    deferred.append { word.uppercased() }
}
print(deferred.map { $0() }.joined())

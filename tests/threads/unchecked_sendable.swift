// `@unchecked Sendable` classes and `nonisolated(unsafe)` (stage 6 of the multi-threaded
// concurrency proposal). The object is shared by every task. Its `var`s trap on an overlapping
// access instead of racing, so here the writes happen before the tasks start and the tasks only
// read, which several threads may do at once.

final class Table: @unchecked Sendable {
    var weights: [Int] = []
    let name: String
    init(name: String) { self.name = name }
}

// A Sendable class may keep a `nonisolated(unsafe) var`; the caller vouches for its accesses.
final class Settings: Sendable {
    let scale: Int
    nonisolated(unsafe) var label = "unset"
    init(scale: Int) { self.scale = scale }
}

enum Defaults {
    nonisolated(unsafe) static var base = 0
}

func score(_ t: Table, _ s: Settings, from: Int) -> Int {
    var sum = 0
    for i in from..<(from + 250) {
        sum += t.weights[i % t.weights.count] * s.scale + Defaults.base
    }
    return sum
}

let table = Table(name: "w")
table.weights = Array(1...10)
let settings = Settings(scale: 3)
settings.label = "x3"
Defaults.base = 1

let total = await withTaskGroup(of: Int.self) { group in
    for k in 0..<8 {
        group.addTask { score(table, settings, from: k * 250) }
    }
    var all = 0
    for await n in group { all += n }
    return all
}
print(table.name, settings.label, total)

// a `@Sendable` closure may capture the object
func reader(_ t: Table, _ s: Settings) -> @Sendable () -> Int {
    { t.weights.count + s.scale }
}
let counts = await withTaskGroup(of: Int.self) { group in
    for _ in 0..<4 { group.addTask { reader(table, settings)() } }
    var all: [Int] = []
    for await n in group { all.append(n) }
    return all
}
print(counts)

// Stored properties without a type annotation take their initializer's type (#124).
enum Mode { case idle, busy }
struct Stats {
    var n = 0
    func doubled() -> Int { n * 2 }
}
func makeLimits() -> (lo: Int, hi: Int) { (lo: 1, hi: 9) }
struct Machine {
    var best = Int.min
    var mode = Mode.idle
    var stats = Stats()
    var table = ["a": 1]
    var memory = [Int](repeating: 0, count: 3)
    var names = [String]()
    var limits = makeLimits()
    var ratio = Double(3) / 2
    var label = "m" + String(7)
    var flags = Array(repeating: false, count: 2)
    mutating func step() {
        best = max(best, 4)
        mode = .busy
        stats.n += 1
        memory[1] = stats.doubled()
        names.append(label)
    }
}
final class Counter {
    var hits = Stats()
    let start = Int.max
    var history = [Mode]()
    func hit() {
        hits.n += 1
        history.append(.idle)
    }
}
struct Box {
    var items = [String]()
    var count = 0
}
var m = Machine()
m.step()
print(m.best, m.mode, m.stats.n, m.table["a"]!, m.memory, m.names, m.limits.hi, m.ratio, m.flags)
let c = Counter()
c.hit()
print(c.hits.n, c.start, c.history.count)
var b = Box()
b.items.append("x")
print(b.items, b.count)

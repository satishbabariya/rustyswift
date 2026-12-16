// Top-level variables are globals (#220): functions, methods and closures use them; each
// read copies the value out, so a call in the same expression may change the global.

var counter = 0
var names: [String] = []
let greeting = makeGreeting()

func makeGreeting() -> String { "hello" }

func bump() -> Int {
    counter += 1
    return 10
}
func record(_ s: String) { names.append(s) }
func next() -> String { counter += 100; return "n\(counter)" }

// reads finish before the call that changes the global runs: no access conflict
_ = bump()
counter = counter + bump()
print(counter)
print(counter, bump())
names.append(next())
record(greeting)
print(names, names.count)
let doubled = { counter * 2 }
print(doubled())

// structs, dictionaries, optionals, closures and classes as globals
struct Stats {
    var calls = 0
    var log: [String] = []
    mutating func note(_ s: String) { calls += 1; log.append(s) }
}
final class Logger {
    var lines = 0
    deinit { print("logger gone") }
}
var stats = Stats()
var cache: [Int: Int] = [:]
var best: Int? = nil
var onEvent: (String) -> Void = { _ in }
var logger = Logger()
var grid = [[0, 0], [0, 0]]

func fib(_ n: Int) -> Int {
    if let v = cache[n] { return v }
    let v = n < 2 ? n : fib(n - 1) + fib(n - 2)
    cache[n] = v
    stats.note("fib \(n)")
    if best == nil || v > best! { best = v }
    return v
}
struct Runner {
    func run() {
        onEvent("run")
        logger.lines += 1
        grid[1][0] += 5
    }
}
func generic<T>(_ x: T) -> T {
    stats.calls += 10
    return x
}
func addAll(_ total: inout Int, _ xs: [Int]) {
    for x in xs { total += x }
}

print(fib(10), stats.calls, cache.count, best ?? -1)
onEvent = { e in print("event", e) }
Runner().run()
print(logger.lines, grid, generic("g"), stats.calls)
addAll(&counter, [1, 2, 3])
print(counter)
// the old logger is destroyed when the global is reassigned; the new one lives until exit,
// and globals are not destroyed at exit
logger = Logger()
print(stats.log.first ?? "", stats.log.count)

// a type's own member of the same name shadows a global inside the type and its extensions
var count = 0
var members: [String] = []
struct Team {
    var members: [String] = []
    var count: Int { members.count }
    mutating func add(_ n: String) {
        members.append(n)
        joined()
    }
}
extension Team {
    func total() -> Int { count + 100 }
}
func joined() {
    count += 1
    members.append("g\(count)")
}
var team = Team()
team.add("a")
team.add("b")
print(team.members, team.count, team.total(), members, count)

// a function that uses a global and also binds the name itself (#240)
var level = 1
func deeper() -> Int {
    level += 1
    if let level = Optional(level * 10) { return level }
    return 0
}
print(deeper(), level)

// a class object in a global `let`, a global named like a Rust keyword, and a top-level loop
// variable with the global's name before its declaration
final class Ticker {
    var n = 0
    func tick() { n += 1 }
}
let ticker = Ticker()
func tickTwice() {
    ticker.tick()
    ticker.tick()
}
var gen = 0
func nextID() -> Int {
    gen += 1
    return gen
}
for step in [1, 2] { _ = step }
var step = 10
func advance() -> Int {
    step += 1
    return step
}
tickTwice()
ticker.tick()
print(ticker.n, nextID(), nextID(), advance(), step)

// `@autoclosure` parameters: the argument is wrapped in a closure, so it is evaluated only when,
// and each time, the function calls it.
func trace(_ label: String, _ value: Int) -> Int {
    print("  evaluated \(label)")
    return value
}

func check(_ condition: @autoclosure () -> Bool, _ message: @autoclosure () -> String = "no message") {
    if !condition() {
        print("failed:", message())
    }
}

func firstNonNil<T>(_ value: T?, _ fallback: @autoclosure () -> T) -> T {
    if let value = value {
        return value
    }
    return fallback()
}

func twice(_ f: @autoclosure () -> Int) -> Int {
    f() + f()
}

struct Logger {
    var enabled: Bool
    func log(_ text: @autoclosure () -> String) {
        if enabled {
            print("log:", text())
        }
    }
}

var count = 3
print("passing check")
check(count < 5, "count is \(trace("message", count))")
print("failing check")
check(count > 5, "count is \(trace("message", count))")
check(count > 5)
let name = "rusty"
check(name.isEmpty, name)
print(name)
print(firstNonNil(7, trace("fallback", 0)))
print(firstNonNil(nil, trace("fallback", 9)))
let missing: String? = nil
print(firstNonNil(missing, name + "swift"))
print(twice(trace("twice", 21)))
let quiet = Logger(enabled: false)
let loud = Logger(enabled: true)
quiet.log("hidden \(trace("quiet", 1))")
loud.log("shown \(trace("loud", 2))")
// in an initializer, the closure reads the fields being initialized
struct Grid {
    var rows: Int
    var cols: Int
    init(_ values: [[Int]]) {
        rows = values.count
        cols = values.first?.count ?? 0
        for row in values {
            check(row.count == cols, "ragged row of \(row.count), expected \(cols)")
        }
        precondition(rows > 0, "empty grid")
        // a `return` in a closure in an init returns from the closure
        let filled = values.filter { r -> Bool in
            if r.isEmpty { return false }
            return true
        }
        precondition(filled.count == rows, "empty row")
    }
}
let g = Grid([[1, 2], [3]])
print(g.rows, g.cols)

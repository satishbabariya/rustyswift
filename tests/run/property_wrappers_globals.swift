// Property wrappers on global variables (Swift rejects them: "property wrappers are not yet
// supported in top-level code"). The storage `_level` is a global like any other: initialized
// when its declaration runs, checked when used; `level` and `$level` are its wrapped and
// projected values, in every function.
@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>
    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
    var projectedValue: ClosedRange<Int> { range }
}
@propertyWrapper
struct Logged<Value> {
    private var stored: Value
    var projectedValue: [String] = []
    init(wrappedValue: Value) { stored = wrappedValue }
    var wrappedValue: Value {
        get { stored }
        set { projectedValue.append("\(stored) -> \(newValue)"); stored = newValue }
    }
}
func addTen(_ n: inout Int) { n += 10 }
@Clamped(0...10) var level = 3
@Logged var history: [Int] = []
func record(_ n: Int) {
    history.append(n)
    level += n
}
struct Point { var x = 0 }
@Logged var origin = Point()
func move() { origin.x += 1 }
record(4)
record(9)
addTen(&level)
print(level, $level, history, $history.count)
move(); move()
print(origin.x, $origin)
// a function and a type's member that shadow the global's name
func shadowed(_ level: Int) -> Int { level * 100 }
struct Meter {
    var level = 7
    func read() -> Int { level }
}
print(shadowed(2), Meter().read(), level)
_level.wrappedValue = 0
print(level)

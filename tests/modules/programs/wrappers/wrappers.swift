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
struct Counted<Value> {
    private var stored: Value
    private(set) var projectedValue = 0
    init(wrappedValue: Value, _ name: String) {
        print("\(name) initialized")
        stored = wrappedValue
    }
    var wrappedValue: Value {
        get { stored }
        set { projectedValue += 1; stored = newValue }
    }
}

@Counted("log") var log: [String] = []
@Counted("adds") private var adds = 0

func record(_ s: String) {
    log.append("\(s): \(score)")
    adds += 1
}

func entries() -> Int { adds + $adds * 100 }

enum Limits {
    @Clamped(100...1000) static var top = 900
}

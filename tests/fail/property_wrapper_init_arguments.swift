// error: missing argument for parameter #2 in call
// error: extra argument in call
// error: missing argument for parameter 'wrappedValue' in call
// error: argument passed to call that takes no arguments
// error: missing argument for parameter 'limit' in property wrapper initializer; add 'wrappedValue' and 'limit' arguments in '@Capped(...)'
// error: incorrect argument label in call (have 'wrappedValue:cap:', expected 'wrappedValue:limit:')
// not-error: no initializer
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
}

@propertyWrapper
struct Zeroed {
    var wrappedValue: Int
    init() { wrappedValue = 0 }
}

@propertyWrapper
struct Capped {
    var wrappedValue: Int
    init(wrappedValue: Int, limit: Int) { self.wrappedValue = min(wrappedValue, limit) }
}

struct Thermostat {
    @Clamped var target = 20
}

enum Volume {
    @Clamped(0...10, 3) static var level = 5
}

func locals() {
    @Clamped(0...10) var unset: Int
    @Zeroed var hits = 3
    @Capped var total = 3
    @Capped(cap: 3) var other = 3
    print(unset, hits, total, other)
}

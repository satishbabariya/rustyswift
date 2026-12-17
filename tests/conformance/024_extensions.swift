// Extensions on standard and user types.
extension Int {
    var isEven: Bool { self % 2 == 0 }
    func times(_ f: () -> Void) {
        for _ in 0..<self {
            f()
        }
    }
}

extension String {
    func shout() -> String { uppercased() + "!" }
    var wordCount: Int { split(separator: " ").count }
}

extension Array {
    func second() -> Element? {
        count > 1 ? self[1] : nil
    }
}

struct Temp {
    var celsius: Double
}

extension Temp {
    var fahrenheit: Double { celsius * 9 / 5 + 32 }
    init(fahrenheit: Double) {
        self.celsius = (fahrenheit - 32) * 5 / 9
    }
}

print(4.isEven, 7.isEven)
3.times { print("hi") }
print("hey".shout())
print("a b  c".wordCount)
print([1, 2, 3].second()!)
print(Temp(celsius: 100).fahrenheit)
print(Temp(fahrenheit: 212).celsius)

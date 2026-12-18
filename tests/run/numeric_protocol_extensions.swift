// Extensions of the numeric protocols, and their static members on generic parameters
// (docs/design/proposals/stdlib-in-rustyswift.md §5.3).

extension BinaryInteger {
    var isOddNumber: Bool { !isMultiple(of: 2) }
    var digitSum: Self {
        var n = self < 0 ? 0 - self : self
        var s: Self = 0
        while n > 0 { s += n % 10; n /= 10 }
        return s
    }
    func clamped(_ lo: Self, _ hi: Self) -> Self { self < lo ? lo : (self > hi ? hi : self) }
    mutating func double() { self *= 2 }
    static func one() -> Self { 1 }
    func nextOdd() -> Self { isOddNumber ? self + 2 : self + 1 }
    func halves() -> (Self, Self) { quotientAndRemainder(dividingBy: 2) }
}

extension FixedWidthInteger {
    var isMaxValue: Bool { self == Self.max }
    var isMinValue: Bool { self == Self.min }
}

extension SignedNumeric where Self: Comparable {
    var absolute: Self { self < 0 ? -self : self }
}

extension Numeric {
    func cubed() -> Self { self * self * self }
}

extension AdditiveArithmetic {
    var isZeroValue: Bool { self == Self.zero }
}

extension FloatingPoint {
    func halfway(to other: Self) -> Self { (self + other) / 2 }
    var isWhole: Bool { truncatingRemainder(dividingBy: 1) == 0 }
    var circle: Self { Self.pi * self * self }
}

func total<T: BinaryInteger>(_ xs: [T]) -> T { xs.reduce(0) { $0 + $1.digitSum } }
func largest<T: FixedWidthInteger>(_: T) -> T { T.max }
func zeros<T: AdditiveArithmetic>(_ xs: [T]) -> Int { xs.filter { $0 == T.zero }.count }
func even<T: BinaryInteger>(_ x: T) -> Bool { x.isMultiple(of: 2) }
func limit<T: BinaryInteger>(_ x: T) -> T { x.clamped(0, 5) }

var v = 21
v.double()
print(v, Int.one(), UInt8.one(), 4.nextOdd(), 7.nextOdd())
print(1234.digitSum, (-56).digitSum, UInt16(909).digitSum, 12.clamped(0, 10), Int8(-3).clamped(0, 5))
print(17.halves(), UInt8(9).halves())
print(Int8.max.isMaxValue, 3.isMaxValue, UInt8(0).isMinValue, Int64.min.isMinValue)
print((-4).absolute, (-2.5).absolute, Int16(7).absolute)
print(3.cubed(), 1.5.cubed(), UInt8(4).cubed())
print(0.isZeroValue, 0.5.isZeroValue, UInt32(0).isZeroValue)
print(1.0.halfway(to: 2.0), Float(3).halfway(to: 4), 2.0.isWhole, 2.5.isWhole)
print(1.0.circle == Double.pi)
print(total([12, 34]), total([UInt8(99)]), largest(Int8(0)), largest(UInt16(0)))
print(zeros([0, 1, 0]), zeros([0.0, 2.0]), even(4), even(UInt8(3)))
print(limit(9), limit(UInt8(3)), limit(-2))

// error: type 'Dice' does not conform to protocol 'RandomNumberGenerator'
// A generator needs `mutating func next() -> UInt64`.
struct Dice: RandomNumberGenerator {
    var state: UInt64
    func next() -> Int {
        return 4
    }
}
print(Dice(state: 1).next())

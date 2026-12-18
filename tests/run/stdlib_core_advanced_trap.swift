// An integer `advanced(by:)` whose result does not fit traps, as in Swift.
// trap: Fatal error: Not enough bits to represent the passed value
let n = Int("100")!
print("start")
print(Int8(100).advanced(by: n))

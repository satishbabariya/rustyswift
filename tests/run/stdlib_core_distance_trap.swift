// An integer `distance(to:)` that `Int` cannot hold traps, as in Swift.
// trap: Fatal error: Distance is not representable in Int
let top = UInt64("18446744073709551615")!
print("start")
print(UInt64(0).distance(to: top))

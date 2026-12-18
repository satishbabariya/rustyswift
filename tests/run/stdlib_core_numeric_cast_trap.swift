// `numericCast` to a type that cannot hold the value traps, as in Swift.
// trap: Fatal error: Negative value is not representable
func narrow<T: BinaryInteger>(_ x: T) -> UInt8 { numericCast(x) }
print("start")
print(narrow(Int("-1")!))

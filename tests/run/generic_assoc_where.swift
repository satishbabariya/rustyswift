// A generic parameter's property requirement has the protocol's associated type
// (`x.magnitude` is a `T.Magnitude`), and a function's where-clause constrains it.
func totalMagnitude<T: BinaryInteger>(_ xs: [T]) -> Int where T.Magnitude: BinaryInteger {
    var s = 0
    for x in xs { s += Int(x.magnitude) }
    return s
}

func widest<T: FixedWidthInteger>(_ x: T) -> Int where T.Magnitude: FixedWidthInteger {
    let m = x.magnitude
    return Int(m) + T.bitWidth
}

print(totalMagnitude([-3, 4, -5]))
print(totalMagnitude([Int8(-128), 127]))
print(widest(Int16(-7)))
print(widest(UInt8(200)))

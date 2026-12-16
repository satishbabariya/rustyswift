// Arithmetic overflow traps at run time instead of wrapping.
// expect-trap
func addAll(_ values: [Int]) -> Int {
    var total = 0
    for v in values {
        total += v
    }
    return total
}
print(addAll([1, 2, 3]))
let nearMax = Int.max - 1
print(nearMax)
var small: UInt8 = 250
small += 5
print(small)
let total = addAll([Int.max, 1])
print("unreachable \(total)")

// A zero stride traps, as in Swift.
// trap: Fatal error: Stride size must not be zero
let step = Int("0")!
print("start")
for i in stride(from: 0, to: 3, by: step) { print(i) }

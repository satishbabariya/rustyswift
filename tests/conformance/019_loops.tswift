// Loops: ranges, stride, while, repeat-while, labels, where, reversed.
for i in 1...3 {
    print("i=\(i)")
}
for i in stride(from: 10, to: 0, by: -3) {
    print(i, terminator: " ")
}
print()
for x in stride(from: 0.0, through: 1.0, by: 0.25) {
    print(x, terminator: " ")
}
print()
var n = 27
var steps = 0
while n != 1 {
    n = n % 2 == 0 ? n / 2 : 3 * n + 1
    steps += 1
}
print("collatz steps: \(steps)")
var k = 0
repeat {
    k += 3
} while k < 10
print(k)
var found: (Int, Int)? = nil
outer: for a in 1...20 {
    for b in a...20 {
        if a * a + b * b == 13 * 13 {
            found = (a, b)
            break outer
        }
    }
}
print(found!)
for i in (0..<4).reversed() {
    print(i, terminator: "")
}
print()
var total = 0
for i in 1...100 where i % 3 == 0 {
    total += i
}
print(total)
for _ in 0..<2 {
    print("hey")
}
let names = ["x", "y", "z"]
for (i, name) in names.enumerated() {
    print("\(i): \(name)")
}
var countdown = 3
while true {
    if countdown == 0 { break }
    countdown -= 1
    if countdown == 1 { continue }
    print("tick \(countdown)")
}

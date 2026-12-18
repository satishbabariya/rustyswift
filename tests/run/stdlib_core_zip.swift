// `zip` comes from `stdlib/Zip.swift` (written in RustySwift, the crate `rustyswift_core`). The
// compiler reads the core's interface, so a `borrow xs` argument is read in place and its
// elements are copied one at a time, as for a sequence parameter of the program's own function:
// the pairs hold values, and `xs` stays usable.
let numbers = [1, 2, 3]
let names = ["one", "two"]
print(Array(zip(numbers, names)))
for (n, name) in zip(borrow numbers, borrow names) {
    print(n, name.uppercased())
}
var pairs = Array(zip(borrow names, borrow numbers))
pairs[0].0 = "uno"
print(pairs, names, numbers)
print(zip(1..., "abc").map { "\($0)\($1)" })
print(zip(borrow numbers, "xy").map { "\($0)\($1)" })
print(zip(numbers.indices, names).map { $0 * 10 + $1.count })
print(zip([1.5, 2.5], stride(from: 0, to: 10, by: 5)).map { $0.0 * Double($0.1) })
print(Array(zip([Int](), names)).isEmpty)
let total = zip(numbers, numbers.dropFirst()).reduce(0) { $0 + $1.0 * $1.1 }
print(total)

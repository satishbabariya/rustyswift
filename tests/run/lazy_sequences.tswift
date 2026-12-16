// #114: swap, sequence(first:next:), repeatElement, lazy sequences
var a = 1
var b = 2
swap(&a, &b)
print(a, b)
var s1 = "x"
var s2 = "y"
swap(&s1, &s2)
print(s1, s2)
let powers = sequence(first: 1, next: { $0 < 100 ? $0 * 3 : nil })
print(Array(powers))
print(Array(repeatElement("ab", count: 3)))
print(Array((1...).lazy.map { $0 * $0 }.filter { $0 % 2 == 1 }.prefix(3)))
let words = ["apple", "fig", "banana", "kiwi"]
let lens = words.lazy.compactMap { $0.count > 3 ? $0.count : nil }
print(Array(lens), words.count)
print((1...).lazy.map { $0 * 2 }.first { $0 > 7 }!)
var total = 0
for x in [1, 2, 3].lazy.map({ $0 * 10 }) {
    total += x
}
print(total)

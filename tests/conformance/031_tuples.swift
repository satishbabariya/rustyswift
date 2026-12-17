// Tuples: indexing, labels, destructuring, swapping, comparison.
let point = (3, 4)
print(point)
print(point.0 * point.1)
let (x, y) = point
print(x + y)
let named = (name: "Ann", score: 91)
print(named.name, named.score)
print(named)
var a = 1, b = 2
(a, b) = (b, a)
print(a, b)

func divmod(_ n: Int, _ d: Int) -> (quotient: Int, remainder: Int) {
    (n / d, n % d)
}
let dm = divmod(17, 5)
print(dm.quotient, dm.remainder)
let (q, _) = divmod(100, 7)
print(q)
print((1, 2) == (1, 2), (1, 2) < (1, 3), ("b", 1) > ("a", 9))
let pairs = [(1, "one"), (2, "two")]
for (n, w) in pairs {
    print("\(n) -> \(w)")
}
let nested = ((1, 2), (3, 4))
print(nested.1.0)
print(nested)

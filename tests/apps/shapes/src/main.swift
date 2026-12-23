// Stores behind `some` and `any`
var tally = makeTally()
print(report(tally))
tally.add(10, to: "z")
print(report(tally), "total \(tally.total())")

var recent = RecentStore<Int>(limit: 2)
recent.set(1, for: "x")
recent.set(2, for: "y")
recent.set(3, for: "z")
print(report(recent), "x is \(recent.value(for: "x", default: -1))")

let stores: [any Store<String, Int>] = [tally, recent]
for s in stores { print("\(s.keys.count) keys:", report(s)) }

var prices = MemoryStore<String, Double>()
prices.add(2.5, to: "tea")
prices.add(1.25, to: "tea")
print("tea \(prices.value(for: "tea")!) total \(prices.total())")

// Conditional conformances
let b1 = Box(value: 3), b2 = Box(value: 5)
print(b1, b1 == b2, b1 < b2, [b2, b1].sorted(), Set([b1, b1, b2]).count)
print(b1.map { "#\($0)" }, b1.map { Double($0) / 2 })
let p = Pair(first: 1, second: 2.5)
print(p == Pair(first: 1, second: 2.5), p.sum())

// Shapes: existentials, `Self` requirements and defaults overridden by conformers
let shapes: [any Shape] = [Circle(radius: 1), Square(side: 3), Circle(radius: 2)]
for s in shapes { print(s.summary()) }
print("biggest is a \(biggest(shapes).name)")
let circles = [Circle(radius: 1), Circle(radius: 3)]
print("circles total \(rounded(circles.totalArea)), largest r=\(circles.largest()!.radius)")
print("doubled square \(rounded(doubled(Square(side: 2)).area))")

// Opaque and constrained sequences
print(Array(evens(upTo: 9)), evens(upTo: 6).sumOfSquares())
let ws = words(in: "the quick brown fox")
print(ws.count, ws.first!, shout(ws), shout(["a", "b"]))
print(sum([1, 2, 3]), sum(Set([4, 5])), sum(1...4), countAll([[1, 2], [3], Set([7, 8, 9])]))
print([1, 2, 2, 5].isSorted(), [3, 1].isSorted(), [1, 2, 3].sumOfSquares())

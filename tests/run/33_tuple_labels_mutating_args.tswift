func minMax(_ xs: [Int]) -> (min: Int, max: Int) { (xs.min()!, xs.max()!) }
let r = minMax([3, 1, 2])
print(r.min, r.max)
let named = (name: "Ann", score: 91)
print(named)
print("got \(r)")
var pairs: [(key: Int, value: String)] = []
pairs.append((1, "one"))
print(pairs[0].value)
for p in pairs { print(p.key, p.value) }

var a = [1, 2, 3]
a.swapAt(0, a.count - 1)
a[1] = a[0]
a.append(a.count)
a[2] += a[0]
var d = [0: 0]
d[1] = d[0]! + 1
print(a, d[1]!)

struct Heap {
    var items: [Int] = [5, 7, 9]
    mutating func popLast() -> Int {
        items.swapAt(0, items.count - 1)
        return items.removeLast()
    }
}
var h = Heap()
print(h.popLast(), h.items)

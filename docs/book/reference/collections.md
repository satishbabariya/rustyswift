# Collections

| tswift | Rust | |
|---|---|---|
| `[T]` / `Array<T>` | `Vec<T>` | ordered, indexed by `Int` |
| `[K: V]` / `Dictionary<K, V>` | `HashMap<K, V>` | unordered; `K: Hashable` |
| `Set<T>` | `HashSet<T>` | unordered, unique elements; `T: Hashable` |

The runtime gives these Rust types Swift's API: `count`, `isEmpty`, `append`, `first`, `map`,
`filter`, `sorted`, and so on. Their semantics are Rust's in one important way: **a collection is
a single owned value**. There is no copy-on-write; `let b = a` moves the array, and `copy a` copies
every element. See [Values and ownership](ownership.md).

## Arrays

```swift
var xs = [5, 3, 8]
xs.append(1)
xs.append(contentsOf: [9, 9])
xs.insert(0, at: 0)
print(xs, xs.count, xs.isEmpty)
print(xs.removeLast(), xs.removeFirst(), xs.popLast()!)
xs.remove(at: 1)
print(xs, xs.first!, xs.last!)
print(xs.contains(8), xs.firstIndex(of: 8)!, xs.firstIndex(where: { $0 > 4 })!)
```

```output
[0, 5, 3, 8, 1, 9, 9] 7 false
9 0 9
[5, 8, 1] 5 1
true 1 0
```

An empty array needs its element type from the context:

```swift
var names: [String] = []
let zeros = Array(repeating: 0, count: 3)
names.append("ann")
print(names, zeros)
```

```output
["ann"] [0, 0, 0]
```

The initializer syntax `[Int]()` is not supported yet
([issue #27](https://github.com/satishbabariya/rustyswift/issues/27)).

### Indexing

`xs[i]` takes an `Int` and **traps** when `i` is out of range, with Swift's message. Reading
`xs[i]` gives you a copy of the element (as in Swift), so it works on a borrowed array and does not
move anything out of it. Ranges give slices:

```swift
var xs = [10, 20, 30, 40]
xs[1] = 21
xs[2] += 1
print(xs[0], xs[1..<3], xs[..<2])
for i in 0..<xs.count where i % 2 == 0 {
    print(i, xs[i])
}
```

```output
10 [21, 31] [10, 21]
0 10
2 31
```

```swift,trap
let xs = [1, 2, 3]
let i = xs.count
print(xs[i])
```

```trap
Fatal error: Index out of range
```

A mutating method can be called through a subscript, and changes the element in place:

```swift
var grid = [[1, 2], [3, 4]]
grid[0].append(9)
grid[1][0] = 0
print(grid)
```

```output
[[1, 2, 9], [0, 4]]
```

Reading one element and writing another of the same array in one statement (`a[i] = a[j]`,
`a.swapAt(0, a.count - 1)`) is rejected by the borrow checker today
([issue #34](https://github.com/satishbabariya/rustyswift/issues/34)); read into a local first.

### Iterating

`for x in xs` consumes the array; `for x in borrow xs` or `xs.iter()` borrows it. `enumerated()`,
`indices`, `zip` and `reversed()` work as in Swift.

```swift
let xs = ["a", "b", "c"]
for (i, x) in xs.enumerated() {
    print(i, x)
}
for i in xs.indices.reversed() {
    print(i, terminator: ",")
}
print()
print(zip([1, 2], ["x", "y"]).map { $0 })
```

```output
0 a
1 b
2 c
2,1,0,
[(1, "x"), (2, "y")]
```

### Algorithms

```swift
let xs = [5, 3, 8, 1]
print(xs.sorted(), xs.sorted(by: >), xs.reversed())
print(xs.map { $0 * 2 }, xs.filter { $0 > 2 }, xs.reduce(0, +))
print(xs.min()!, xs.max()!, xs.allSatisfy { $0 > 0 })
print(["1", "x", "3"].compactMap { Int($0) }, [[1, 2], [3]].flatMap { $0 })
print(xs.prefix(2), xs.suffix(2), xs.dropFirst(), xs.dropLast(2))
print(["b", "a"].joined(separator: ", "))

var ys = [3, 1, 2]
ys.sort()
ys.reverse()
ys.removeAll(where: { $0 == 2 })
print(ys)
```

```output
[1, 3, 5, 8] [8, 5, 3, 1] [1, 8, 3, 5]
[10, 6, 16, 2] [5, 3, 8] 17
1 8 true
[1, 3] [1, 2, 3]
[5, 3] [8, 1] [3, 8, 1] [5, 3]
b, a
[3, 1]
```

Concatenating arrays with `+` and `+=` is not supported yet
([issue #29](https://github.com/satishbabariya/rustyswift/issues/29)); use `append(contentsOf:)`.

```swift,fail
let a = [1, 2]
let b = [3]
print(a + b)
```

```error
cannot add `[Int]`
```

## Dictionaries

```swift
var ages: [String: Int] = ["ann": 31, "bob": 27]
ages["cy"] = 40
ages["bob"] = nil
ages["ann", default: 0] += 1
print(ages["ann"]!, ages["zed"] ?? 0, ages.count)
print(ages.removeValue(forKey: "cy")!, ages.keys.sorted())

var counts: [Character: Int] = [:]
let letters: [Character] = ["a", "b", "a"]
for c in letters {
    counts[c, default: 0] += 1
}
print(counts["a"]!, counts["b"]!)
```

```output
32 0 2
40 ["ann"]
2 1
```

- `d[k]` is an optional; assigning `nil` removes the key.
- `d[k, default: v]` reads with a default, and can be modified in place (`+= 1`, `.append(x)`).
- `keys` and `values` are collections; sort them for a stable order.

**Iteration order is unspecified**, as in Swift, and it changes from run to run (Rust's `HashMap`
uses a random seed). Sort when you print:

```swift
let stock = ["pear": 3, "apple": 5, "fig": 1]
for (fruit, n) in stock.sorted(by: { $0.key < $1.key }) {
    print(fruit, n)
}
let grouped = Dictionary(grouping: ["apple", "avocado", "banana"], by: { String($0.prefix(1)) })
print(grouped["a"]!, grouped["b"]!)
```

```output
apple 5
fig 1
pear 3
["apple", "avocado"] ["banana"]
```

`String` keys are compared byte for byte, not canonically. See [Strings](strings.md).

## Sets

```swift
var s: Set<String> = ["x", "y"]
s.insert("z")
s.remove("x")
print(s.count, s.contains("y"), s.sorted())

let a: Set<Int> = [1, 2, 3]
let b: Set<Int> = [2, 3, 4]
print(a.subtracting(borrow b).sorted(), a.symmetricDifference(borrow b).sorted())
print(a.union(borrow b).count, a.isSubset(of: borrow b), a.isDisjoint(with: borrow b))
```

```output
2 true ["y", "z"]
[1] [1, 4]
4 false false
```

An array literal builds a set where a `Set` is expected. Set algebra methods take any sequence; pass
`borrow b` to keep `b` (without it, the argument is consumed). `intersection` currently reaches
Rust's own `HashSet::intersection`, so `a.intersection(borrow b)` is a lazy
Rust iterator rather than a `Set`; use `subtracting` and `symmetricDifference`, or
`a.filter { b.contains($0) }`, until the lowering renames it
([issue #46](https://github.com/satishbabariya/rustyswift/issues/46)).

## Your own types as elements and keys

An element type needs `Equatable` for `contains` and `firstIndex(of:)`, `Comparable` for `sorted()`
and `min()`, and `Hashable` to be a `Set` element or a dictionary key. Declaring the protocol
derives the implementation:

```swift
struct Point: Hashable, Copyable {
    var x: Int
    var y: Int
}

var visited: Set<Point> = []
visited.insert(Point(x: 0, y: 0))
visited.insert(Point(x: 0, y: 0))
visited.insert(Point(x: 1, y: 0))
let names: [Point: String] = [Point(x: 0, y: 0): "origin"]
print(visited.count, names[Point(x: 0, y: 0)]!)
```

```output
2 origin
```

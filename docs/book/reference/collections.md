# Collections

| RustySwift | Rust | |
|---|---|---|
| `[T]` / `Array<T>` | `Vec<T>` | ordered, indexed by `Int` |
| `[K: V]` / `Dictionary<K, V>` | `HashMap<K, V>` | unordered; `K: Hashable` |
| `Set<T>` | `HashSet<T>` | unordered, unique elements; `T: Hashable` |

The runtime gives these Rust types Swift's API: `count`, `isEmpty`, `append`, `first`, `map`,
`filter`, `sorted`, and so on. Their semantics are Rust's in one important way: **a collection is
a single owned value**. There is no copy-on-write; `let b = a` moves the array at `a`'s last use,
and copies every element (as `copy a` does) when `a` is used again. See [Values and ownership](ownership.md).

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
var scores = [Int]()
let zeros = Array(repeating: 0, count: 3)
let letters = Array("abc")
names.append("ann")
scores.append(10)
print(names, scores, zeros, letters)
```

```output
["ann"] [10] [0, 0, 0] ["a", "b", "c"]
```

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

A slice (`xs[2...]`, and the results of `dropFirst`, `dropLast`, `prefix` and `suffix`) is an
`ArraySlice`. As in Swift it keeps the indices of the Array it came from: its `startIndex` is the
index of its first element, and `firstIndex(of:)` gives an index that is valid in the base Array
too. Unlike Swift's, a slice is a copy of the elements, not a view that shares storage. Write
`Array(slice)` to get an Array indexed from 0.

```swift
let xs = [10, 20, 30, 40, 50]
let tail = xs[2...]
let i = tail.firstIndex(of: 40)!
print(tail, tail.startIndex, i, tail[i], xs[i], xs.dropFirst(3).indices)
```

```output
[30, 40, 50] 2 3 40 40 3..<5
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

Reading the array in the arguments of a statement that changes it works as in Swift: the
arguments are evaluated first.

```swift
var a = [1, 2, 3]
a[0] = a[2]
a.swapAt(1, a.count - 1)
print(a)
```

```output
[3, 3, 2]
```

### Iterating

`for x in xs` borrows the array when it is used after the loop and the body does not change it, and
consumes it otherwise; `for x in borrow xs` or `xs.iter()` always borrows it. An array (or a
set, or a dictionary) of class references that the loop would consume is the exception. Iterating a variable copies it, an
`Rc` bump per element, so the objects are not released in the middle of the loop, and the
variable stays usable after it. `enumerated()`, `indices`, `zip` and `reversed()` work as in
Swift.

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
var zs = [1, 2, 3, 4, 5]
zs.removeSubrange(1..<3)
zs.replaceSubrange(0...0, with: [7, 8])
print(zs)
```

```output
[1, 3, 5, 8] [8, 5, 3, 1] [1, 8, 3, 5]
[10, 6, 16, 2] [5, 3, 8] 17
1 8 true
[1, 3] [1, 2, 3]
[5, 3] [8, 1] [3, 8, 1] [5, 3]
b, a
[3, 1]
[7, 8, 4, 5]
```

`contains(where:)`, `allSatisfy`, `first(where:)`, `count(where:)`, `reduce`, `reduce(into:_:)`,
`min()`, `max()`, `min(by:)`, `max(by:)`, `sorted()`, `sorted(by:)`, `forEach`, `firstIndex(where:)`,
`first` and `underestimatedCount` are written in RustySwift, in the standard library's `Sequence.swift`, as one
`extension Sequence` for every sequence: arrays, ranges, sets, dictionaries, strings, your own
sequences and a value of a generic `S: Sequence`. A method of the same name in your own extension
of a type (`extension Array where Element == Int`) is called instead. `contains(where:)`,
`allSatisfy` and `first(where:)` stop at the first element that decides the result, and `min()` and `max()` return
the first of equal elements, as Swift's do. `contains(_:)`, `firstIndex(of:)` and `lastIndex(of:)`
are written there too, for arrays, slices, ranges and your own sequences (a `Set` and a `String`
keep their own `contains`), and so are `starts(with:)`, `elementsEqual(_:)`,
`lexicographicallyPrecedes(_:)` (a `String` has its own, which take any sequence of
Characters: [Strings](strings.md#iterating-over-characters)), `split`, `last`, `last(where:)`, `lastIndex(where:)`,
`prefix(while:)`, `drop(while:)`, `reversed()`, `chunks(ofCount:)`, `filter`, `prefix(_:)`,
`suffix(_:)`, `dropFirst` and `dropLast` (an Array's own `prefix(_:)`, `suffix(_:)`, `dropFirst`
and `dropLast` return an `ArraySlice`, and a `String`'s return a `String`).
`underestimatedCount` is the count of an array, a range, a set, a dictionary and a string, and 0
for your own sequences and for a value of a generic `S: Sequence` whose elements are not plain
values (counting those would copy them).

`+` concatenates two arrays without consuming them, and `+=` appends:

```swift
let a = [1, 2]
let b = [3]
var c = a + b
c += [4, 5]
print(a, b, c)
print([1, 2, 3].reduce(into: 0) { $0 += $1 })
```

```output
[1, 2] [3] [1, 2, 3, 4, 5]
6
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
print(a.intersection(borrow b).sorted(), a.subtracting(borrow b).sorted(), a.symmetricDifference(borrow b).sorted())
print(a.union(borrow b).count, a.isSubset(of: borrow b), a.isDisjoint(with: borrow b))
```

```output
2 true ["y", "z"]
[2, 3] [1] [1, 4]
4 false false
```

An array literal builds a set where a `Set` is expected, and `Set(seq)` builds one from any
sequence. Set algebra methods take their argument as a borrow or as a sequence; write `borrow b`
to keep `b`. They read a borrowed argument in place and copy only the elements they add to the
result, so `a.union(borrow b)` of two `Set<String>`s copies the strings of `b` that `a` does not
hold, and `a.isSuperset(of: borrow b)` copies none. The algebra is written in RustySwift, in the
standard library's `Set.swift`.

`s.insert(x)` as a statement, where its result is not used, inserts `x` without copying it to
return `memberAfterInsert`.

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

A type can define equality and hashing itself, as in Swift: a `static func ==` replaces the derived
comparison, and a `func hash(into hasher: inout Hasher)` replaces the derived hash. Combine the
same properties that `==` compares:

```swift
struct Name: Hashable {
    var first: String
    var nick: String
    static func == (a: Name, b: Name) -> Bool { a.first == b.first }
    func hash(into hasher: inout Hasher) { hasher.combine(first) }
}

let names: Set = [Name(first: "Ada", nick: "a"), Name(first: "Ada", nick: "b")]
print(names.count)
```

```output
1
```

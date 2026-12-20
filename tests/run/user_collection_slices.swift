// Range subscripts of a program's own collection give a `Slice` that keeps the
// collection's indices; `SubSequence` and `Index` in a `Collection` extension.
struct Pos: Comparable, CustomStringConvertible {
    let n: Int
    static func < (a: Pos, b: Pos) -> Bool { a.n < b.n }
    var description: String { "@\(n)" }
}

struct Squares: RandomAccessCollection {
    let size: Int
    var startIndex: Pos { Pos(n: 0) }
    var endIndex: Pos { Pos(n: size) }
    func index(after i: Pos) -> Pos { Pos(n: i.n + 1) }
    func index(before i: Pos) -> Pos { Pos(n: i.n - 1) }
    subscript(i: Pos) -> Int { i.n * i.n }
}

extension Collection {
    func secondIndex() -> Index? {
        isEmpty ? nil : index(after: startIndex)
    }
    func pairs() -> [SubSequence] {
        var out: [SubSequence] = []
        var i = startIndex
        while i != endIndex {
            let j = index(i, offsetBy: 2, limitedBy: endIndex) ?? endIndex
            out.append(self[i..<j])
            i = j
        }
        return out
    }
    func dropHead() -> SubSequence { self[index(after: startIndex)...] }
}

let sq = Squares(size: 6)
let mid = sq[Pos(n: 2)..<Pos(n: 5)]
print(Array(mid), mid.startIndex, mid.endIndex, mid.count)
print(mid.first!, mid.last!, mid[Pos(n: 3)], mid.reduce(0, +), mid.max()!)
print(Array(sq[Pos(n: 4)...]), Array(sq[..<Pos(n: 2)]), Array(sq[Pos(n: 1)...Pos(n: 2)]))
for x in sq[Pos(n: 3)..<Pos(n: 5)] { print("x", x) }
print(sq.secondIndex()!, [7, 8, 9].secondIndex()!)
print(sq.pairs().map { Array($0) })
print(sq.pairs().map { $0.startIndex })
print([1, 2, 3, 4, 5].pairs().map { Array($0) })
print(Array(sq.dropHead()), sq.dropHead().startIndex)
let inner = mid[Pos(n: 3)..<Pos(n: 5)]
print(Array(inner), inner.startIndex)

// `C.SubSequence` of a generic collection parameter
func tail<C: Collection>(_ c: C) -> C.SubSequence { c[c.index(after: c.startIndex)...] }
print(Array(tail(sq)), Array(tail([1, 2, 3])))

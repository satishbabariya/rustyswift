// `any Sequence<T>` and `any Collection<T>` (primary associated types) take any sequence or
// collection of `T`: an Array, a Set, a range, a stride, the program's own collection.
struct Digits: RandomAccessCollection {
    var startIndex: Int { 0 }
    var endIndex: Int { 3 }
    subscript(i: Int) -> Int { i + 7 }
}

func sum(_ xs: any Sequence<Int>) -> Int { xs.reduce(0, +) }
func size(_ xs: any Collection<Int>) -> Int { xs.count }
func head(_ xs: any BidirectionalCollection<String>) -> String { xs.first ?? "-" }

print(sum([1, 2]), sum(Set([3])), sum(1...3), sum(stride(from: 0, to: 10, by: 5)), sum(Digits()))
print(size([1, 2]), size(Set([3])), size(1...3), size(Digits()), head(["q", "r"]), head([]))
let groups: [any Collection<Int>] = [[1, 2], Set([3]), 4..<9, Digits()]
print(groups.map { $0.count }, groups.reduce(0) { $0 + $1.count })
var seqs: [any Sequence<Int>] = [[1], 2...3]
seqs.append(Set([10]))
print(seqs.map { $0.reduce(0, +) }, seqs.map { Array($0).count })
let erased: any Collection<Int> = [5, 6, 7]
print(erased.count, erased.first!, Array(erased.reversed()), erased.contains(6))

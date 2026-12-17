// error: storing class 'Bag' as a sequence inside another type (an Array, an Optional, a tuple) is not supported yet
final class Bag: Sequence {
    var items: [Int] = [1, 2]
    func makeIterator() -> IndexingIterator<[Int]> { items.makeIterator() }
}
struct Many<S: Sequence> { let all: [S] }
let m = Many(all: [Bag(), Bag()])
print(m.all.count)

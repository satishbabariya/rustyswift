struct Pair<A, B> { var first: A; var second: B }
typealias IntPair = Pair<Int, Int>
let p = IntPair(first: 1, second: 2)
let q: IntPair = .init(first: 3, second: 4)
print(p.first + q.second)

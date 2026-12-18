// a throwing closure stops the algorithm at its error: the iterator is not advanced further,
// and an endless one ends
enum E: Error { case bad }
var n = 0
let it = AnyIterator<Int> { n += 1; return n }
do {
    try it.forEach { x in if x == 3 { throw E.bad } }
} catch { print("caught at", n) }
print(it.next() ?? -1)
let ones = AnyIterator<Int> { 1 }
do {
    _ = try ones.map { _ -> Int in throw E.bad }
} catch { print("endless stopped") }

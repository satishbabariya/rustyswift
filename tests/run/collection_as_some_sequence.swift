// A generic collection (not a Rust sequence) passed for `some Sequence<T>` or `S: Sequence`
func total(_ xs: some Sequence<Int>) -> Int { xs.reduce(0, +) }
func count<S: Sequence>(_ s: S) -> Int { var n = 0; for _ in s { n += 1 }; return n }
func viaGeneric<C: Collection>(_ c: C) -> Int where C.Element == Int { total(c) + count(c) * 100 }
func viaBi<C: BidirectionalCollection>(_ c: C) -> Int where C.Element == Int { total(c) }
extension Collection where Element == Int {
    func sumAll() -> Int { total(self) }
}
struct Two: RandomAccessCollection {
    var startIndex: Int { 0 }
    var endIndex: Int { 2 }
    subscript(i: Int) -> Int { i + 10 }
}
print(viaGeneric([1, 2, 3]), viaBi([5, 6]), [7, 8].sumAll(), Two().sumAll(), viaGeneric(Two()))

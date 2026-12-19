final class Tag: Identifiable { typealias ID = Int; let id: Int = 1 }
func firstID<T: Identifiable>(_ xs: [T]) -> T.ID? { xs.first?.id }
print(firstID([Tag()]) ?? 0)
protocol Source { associatedtype Item; func get() -> Self.Item; var last: Self.Item { get } }
final class Counter: Source {
    var n = 0
    func get() -> Int { n += 1; return n }
    var last: Int { n }
}
func twice<S: Source>(_ s: S) -> [S.Item] { [s.get(), s.get(), s.last] }
print(twice(Counter()))

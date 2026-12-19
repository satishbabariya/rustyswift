func runAll<T>(_ fs: [() throws -> T]) throws -> [T] { try fs.map { try $0() } }
func applyAll<T>(_ x: T, _ fs: [(T) -> T]) -> T { fs.reduce(x) { acc, f in f(acc) } }
func lookup<V>(_ table: [String: () -> V], _ key: String) -> V? { table[key].map { $0() } }
func firstOf<T>(_ xs: [T]) -> T? { xs.first }
func pairs<K, V>(_ d: [K: V]) -> Int { d.count }

print(try runAll([{ 1 }, { 2 }]))
print(applyAll(3, [{ $0 + 1 }, { $0 * 10 }]))
print(applyAll("a", [{ $0 + "b" }, { $0.uppercased() }]))
print(lookup(["one": { 1 }, "two": { 2 }], "two") ?? -1)
print(firstOf([5, 6]) ?? 0)
print(firstOf(["x"]) ?? "")
print(pairs(["a": 1, "b": 2]))
func countKeys<K, V>(_ d: [K: V]) -> Int { d.count }
func unique<T>(_ s: Set<T>) -> [T] { Array(s) }
print(countKeys([1: "a", 2: "b", 3: "c"]))
print(unique(Set([4, 4, 4])))

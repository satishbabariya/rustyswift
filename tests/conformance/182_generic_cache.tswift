// A generic memoizing cache class: Key constrained to Hashable, values produced by a stored
// loader closure, private(set) statistics, and instances with different type arguments.
// Ownership: the key is copied into the loader call and the value into the store
// (valid Swift 5.9+).
final class Cache<Key: Hashable, Value> {
    private var store: [Key: Value] = [:]
    private let loader: (Key) -> Value
    private(set) var loads = 0
    init(loader: @escaping (Key) -> Value) {
        self.loader = loader
    }
    func value(for key: Key) -> Value {
        if let v = store[key] {
            return v
        }
        loads += 1
        let v = loader(copy key)
        store[key] = copy v
        return v
    }
    var count: Int { store.count }
}

let squares = Cache<Int, Int> { $0 * $0 }
print(squares.value(for: 4), squares.value(for: 4), squares.value(for: 5), squares.loads, squares.count)
let lengths = Cache<String, Int> { $0.count }
let words = ["swift", "rust", "swift", "go", "rust"]
print(words.map { lengths.value(for: $0) }, lengths.loads)
let shout = Cache<String, String> { $0.uppercased() + "!" }
print(shout.value(for: "hi"), shout.loads)

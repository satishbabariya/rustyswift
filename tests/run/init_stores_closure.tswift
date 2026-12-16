// #215: an initializer stores an @escaping closure parameter in a stored property
// (classes, generic classes, structs).
final class Button {
    let label: String
    let action: (Int) -> String
    init(label: String, action: @escaping (Int) -> String) {
        self.label = label
        self.action = action
    }
}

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
}

struct Validator {
    let name: String
    let check: (String) -> Bool
    init(_ name: String, check: @escaping (String) -> Bool) {
        self.name = name
        self.check = check
    }
}

let b = Button(label: "go") { "clicked \($0)x" }
print(b.label, b.action(2))
let squares = Cache<Int, Int> { $0 * $0 }
print(squares.value(for: 4), squares.value(for: 4), squares.value(for: 5), squares.loads)
let shout = Cache<String, String> { $0.uppercased() + "!" }
print(shout.value(for: "hi"), shout.loads)
let v = Validator("short") { $0.count < 5 }
print(v.name, v.check("abc"), v.check("abcdef"))

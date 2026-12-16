struct Box<T> {
    var value: T
    func describe(_ x: Int) -> String { "int \(x)" }
    func describe(_ x: String) -> String { "string \(x)" }
    func describe<U>(_ x: [U]) -> String { "array \(x.count)" }
}
let b = Box(value: 1)
print(b.describe(1), b.describe("s"), b.describe([1, 2]))

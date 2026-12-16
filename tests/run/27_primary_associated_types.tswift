protocol Container<Item> {
    associatedtype Item
    func items() -> [Self.Item]
}
struct Bag: Container {
    typealias Item = Int
    var xs: [Int]
    func items() -> [Int] { copy xs }
}
struct Words: Container {
    typealias Item = String
    var ws: [String]
    func items() -> [String] { copy ws }
}
func total(_ c: some Container<Int>) -> Int {
    var s = 0
    for x in c.items() { s += x }
    return s
}
func joined(_ c: borrowing some Container<String>) -> String {
    c.items().joined(separator: " ")
}
print(total(Bag(xs: [1, 2, 3])))
print(joined(Words(ws: ["hi", "there"])))

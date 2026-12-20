// Printing the elements of a generic collection in its own extensions (#233)
struct Ring<Element>: RandomAccessCollection {
    var items: [Element]
    var startIndex: Int { 0 }
    var endIndex: Int { items.count }
    subscript(i: Int) -> Element { items[i] }
}
extension Ring: CustomStringConvertible {
    var description: String { "Ring[" + map { "\($0)" }.joined(separator: ", ") + "]" }
}
extension Ring {
    func show() { for x in self { print(x) } }
}
print(Ring(items: [1, 2]))
Ring(items: ["a"]).show()

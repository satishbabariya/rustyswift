protocol Container { associatedtype Item; var items: [Item] { get } }
struct Bag: Container { var items: [Int] }
struct Weights: Container { var items: [Double] }
extension Container where Item: Numeric {
    var sum: Item { items.reduce(0, +) }
    var plusOne: [Item] { items.map { $0 + 1 } }
}
print(Bag(items: [1, 2, 3]).sum, Weights(items: [0.5, 0.25]).sum)
print(Bag(items: [1]).plusOne, Weights(items: [1.5]).plusOne)

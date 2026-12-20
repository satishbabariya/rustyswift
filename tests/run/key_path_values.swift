// Key paths as values: what RustySwift prints where Swift prints addresses (class properties,
// computed properties, subscripts), and paths through Rust-side shapes (docs/design/decisions/key-paths.md)
struct Inventory {
    var counts: [String: Int]
    var shelves: [[String]]
    var total: Int { counts.values.reduce(0, +) }
}
final class Store {
    var inventory = Inventory(counts: ["apple": 3], shelves: [["a"], ["b", "c"]])
    var name = "corner"
}
let apples = \Inventory.counts["apple"]
let shelf = \Inventory.shelves[1][0]
let total = \Inventory.total
let storeName = \Store.name
let storeApples = (\Store.inventory).appending(path: apples)
print(apples, shelf, total, storeName, storeApples)
let store = Store()
store[keyPath: storeApples] = 10
store[keyPath: \Store.inventory.shelves[1]].append("d")
print(store.inventory.counts["apple"]!, store.inventory.shelves, store[keyPath: \Store.inventory.total])
let key = "pear"
let pears = \Inventory.counts[key]
var inv = store.inventory
inv[keyPath: pears] = 2
print(inv[keyPath: pears]!, pears == \Inventory.counts["pear"], pears == apples)
let selfPath = \Store.self
print(store[keyPath: selfPath].name, selfPath)

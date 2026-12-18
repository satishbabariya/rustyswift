// `reduce`'s initial value has the type the combining closure returns, not the element's.
struct Item {
    var name: String
    var price: Double
    var qty: Int
}

let items = [Item(name: "a", price: 1.5, qty: 2), Item(name: "b", price: 2.0, qty: 3)]
print(items.reduce(0) { $0 + $1.price })
print(items.reduce(0) { acc, item in acc + item.price * Double(item.qty) })
print(items.reduce(0) { $0 + $1.qty })
print(items.reduce("") { $0 + $1.name })
print(items.map { $0.price }.reduce(0, +))
let ws: [Float] = [0.5, 0.25]
print(ws.reduce(0, +))

import Shop
class Percent: Discount { let p: Double; init(_ p: Double) { self.p = p }
    override func apply(_ x: Double) -> Double { x * (1 - p / 100) }; override var name: String { "\(Int(p))%" } }
let apple = Item(sku: "apple", price: 0.5), pear = Item(sku: "pear", price: 0.75)
var cart = Cart<Item>(); cart.add(apple, qty: 4); cart.add(pear); cart.add(apple)
print(cart.total, cart.lines[apple]!, [pear, apple].cheapest!)
let w = Warehouse(["apple": 3])
for (s, n) in [("apple", 2), ("apple", 2), ("kiwi", 1)] {
    do { print("left", try w.take(s, n)) } catch let e as ShopError { print("error", e, e == .outOfStock("apple")) } catch { print("?") }
}
print(receipt([apple, pear], discount: Percent(20)), receipt([apple], discount: Discount()))
let ds: [Discount] = [Discount(), Percent(50)]
print(ds.map { $0.apply(10) }, ds.map(\.name))
print(spread([apple, pear]))

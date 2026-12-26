protocol Priced { var price: Double { get } }
struct Item: Priced, Hashable { let price: Double }
struct Cart<T: Priced & Hashable> {
    var lines: [T: Int] = [:]
    var total: Double { lines.reduce(0) { $0 + $1.key.price * Double($1.value) } }
    var total2: Double { lines.reduce(0) { acc, kv in acc + kv.key.price * Double(kv.value) } }
    func t3() -> Double { var s = 0.0; for (k, v) in lines { s += k.price * Double(v) }; return s }
}
struct Cart2<T: Priced> { var xs: [T]; var total: Double { xs.reduce(0) { $0 + $1.price } } }
var c = Cart<Item>(); c.lines[Item(price: 2)] = 3
print(c.total, c.total2, c.t3(), Cart2(xs: [Item(price: 1)]).total)

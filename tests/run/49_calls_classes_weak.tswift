// #149: d[k]!.prop on class references; #150: d[x.key] = x; #152: [weak s] + guard let s;
// #154: callAsFunction
final class Product {
    var stock: Int
    let sku: String
    init(sku: String, stock: Int) { self.sku = sku; self.stock = stock }
}
final class Catalog {
    var items: [String: Product] = [:]
    func add(_ p: Product) {
        items[p.sku] = p
    }
}
let c = Catalog()
c.add(Product(sku: "a", stock: 3))
c.items["a"]!.stock -= 1
let w = Product(sku: "w", stock: 1)
let byName: [String: Product] = ["w": copy w]
byName["w"]!.stock += 10
print(c.items.count, c.items["a"]!.stock, byName["w"]!.stock, w.stock, byName["w"]! === w)

struct Item { let key: String; var n: Int }
var d: [String: Item] = [:]
let it = Item(key: "k", n: 1)
d[it.key] = it
print(d["k"]!.n)

final class Sensor {
    var reading = 21
}
func makeReader(_ s: Sensor) -> () -> Int {
    return { [weak s] in
        guard let s else { return -1 }
        return s.reading
    }
}
let sensor = Sensor()
let read = makeReader(copy sensor)
print(read())

struct Line {
    let m: Int
    let b: Int
    func callAsFunction(_ x: Int) -> Int { m * x + b }
}
struct Counter {
    var n = 0
    mutating func callAsFunction() -> Int { n += 1; return n }
}
let f = Line(m: 2, b: 1)
var counter = Counter()
_ = counter()
print(f(3) + 1, counter(), Line(m: 1, b: 1)(1))

// Closures as strategies: discount rules are functions returned from factory functions,
// composed with a higher-order `then`, selected by name through a switch, and applied to a
// cart of line items in integer cents.
// Ownership: the cart is `borrowing` and reused values are passed with `copy` (valid Swift 5.9+).
struct Line {
    let sku: String
    let cents: Int
    let qty: Int
}

func percentOff(_ p: Int) -> (Int) -> Int {
    return { total in total - total * p / 100 }
}

func flatOff(_ amount: Int, over threshold: Int) -> (Int) -> Int {
    return { total in total >= threshold ? total - amount : total }
}

func capAt(_ limit: Int) -> (Int) -> Int {
    return { total in min(total, limit) }
}

func then(_ f: @escaping (Int) -> Int, _ g: @escaping (Int) -> Int) -> (Int) -> Int {
    return { x in g(f(x)) }
}

func strategy(named name: String) -> (Int) -> Int {
    switch name {
    case "tenpct": return percentOff(10)
    case "fiver": return flatOff(500, over: 3000)
    case "combo": return then(percentOff(10), flatOff(500, over: 3000))
    case "capped": return then(percentOff(5), capAt(4000))
    default: return { $0 }
    }
}

func money(_ cents: Int) -> String {
    let c = cents % 100
    return "$\(cents / 100).\(c < 10 ? "0" : "")\(c)"
}

func subtotal(_ cart: borrowing [Line], where keep: (Line) -> Bool) -> Int {
    var t = 0
    for l in copy cart where keep(copy l) {
        t += l.cents * l.qty
    }
    return t
}

let cart = [
    Line(sku: "book", cents: 1299, qty: 2),
    Line(sku: "pen", cents: 199, qty: 5),
    Line(sku: "lamp", cents: 2450, qty: 1),
]
let all = subtotal(cart) { _ in true }
let cheap = subtotal(cart) { $0.cents < 1000 }
print(money(all), money(cheap))
for name in ["none", "tenpct", "fiver", "combo", "capped"] {
    let f = strategy(named: copy name)
    print(name, money(f(all)), money(f(cheap)))
}
let triple = then(then(percentOff(50), percentOff(50)), flatOff(1, over: 0))
print(triple(1000), triple(3), [100, 250, 999].map(percentOff(20)))

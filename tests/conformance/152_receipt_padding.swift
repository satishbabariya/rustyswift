// Formatting a receipt with padding: left/right alignment helpers built on
// String(repeating:count:), money formatting from integer cents, and a totals line.
func padRight(_ s: String, _ width: Int) -> String {
    s.count >= width ? s : s + String(repeating: " ", count: width - s.count)
}

func padLeft(_ s: String, _ width: Int) -> String {
    s.count >= width ? s : String(repeating: " ", count: width - s.count) + s
}

func money(_ c: Int) -> String {
    let sign = c < 0 ? "-" : ""
    let a = abs(c)
    let frac = a % 100
    return sign + "\(a / 100)." + (frac < 10 ? "0\(frac)" : "\(frac)")
}

struct Line {
    let item: String
    let qty: Int
    let unitCents: Int
}

let lines = [
    Line(item: "Coffee", qty: 2, unitCents: 350),
    Line(item: "Bagel", qty: 1, unitCents: 225),
    Line(item: "Orange juice", qty: 3, unitCents: 199),
]
let w = lines.map { $0.item.count }.max()!
var total = 0
print(padRight("ITEM", w) + " | " + padLeft("QTY", 3) + " | " + padLeft("PRICE", 8))
print(String(repeating: "-", count: w + 3 + 3 + 3 + 8))
for l in lines {
    let price = l.qty * l.unitCents
    total += price
    print(padRight(l.item, w) + " | " + padLeft("\(l.qty)", 3) + " | " + padLeft(money(price), 8))
}
print(padLeft("TOTAL", w + 6) + " | " + padLeft(money(total), 8))
print(money(-5), money(7), money(1234), padLeft("toolong", 3))

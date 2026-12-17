// Width and precision without Foundation: `"\(x, format: ".2")"` and `String(x, format:)` take
// Rust's format spec and lower to `format!` (#427).
let price = 9.5
let name = "Ada"
print("Total: \(price, format: ".2")")
print(String(price, format: ">8.3") + "|")
print("[\(name, format: "<6")][\(name, format: "^7")][\(42, format: "05")][\(255, format: "x")][\(255, format: "#X")]")
print("\(3.14159, format: "+.1e")", "\(-7, format: "+")", "\(true, format: ">6")")
struct Item { var qty: Int; var unit: Double }
let rows = [("apples", Item(qty: 3, unit: 1.25)), ("kiwis", Item(qty: 12, unit: 0.5))]
for (n, it) in rows {
    print("\(n, format: "<8")\(it.qty, format: ">4") x \(it.unit, format: ">6.2")")
}
let c: Character = "z"
print("\(c, format: ">3")", "\(1.0, format: "")", "\(name.count, format: "03")")
// a width or precision named by an `Int` variable (`width$`), converted to Rust's `usize`
let width = 9
let digits = 3
print("[\(name, format: ">width$")][\(price, format: "<width$.digits$")]")
func cell(_ s: String, _ w: Int) -> String { "\(s, format: "^w$")" }
print("[" + cell("mid", 7) + "]")

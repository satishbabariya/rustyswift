import JSONKit

/// A line item of the inventory, read out of the JSON.
struct Item {
    let sku: String
    let name: String
    let price: Double
    let qty: Int
    let kind: String

    var value: Double { price * Double(qty) }
}

enum ReportError: Error, CustomStringConvertible {
    case field(String, Int)

    var description: String {
        switch self {
        case .field(let name, let i): return "item \(i) has no valid '\(name)'"
        }
    }
}

func items(of doc: borrowing JSON) throws(ReportError) -> [Item] {
    guard case .array(let list) = doc.member("items") ?? .null else { return [] }
    var out: [Item] = []
    for (i, entry) in list.enumerated() {
        guard let sku = entry.member("sku")?.stringValue else { throw ReportError.field("sku", i) }
        guard let name = entry.member("name")?.stringValue else { throw ReportError.field("name", i) }
        guard let price = entry.member("price")?.doubleValue else { throw ReportError.field("price", i) }
        guard let qty = entry.member("qty")?.doubleValue else { throw ReportError.field("qty", i) }
        let kind = entry.member("kind")?.stringValue ?? "other"
        out.append(Item(sku: sku, name: name, price: price, qty: Int(qty), kind: kind))
    }
    return out
}

func money(_ d: Double) -> String {
    let cents = Int((d * 100).rounded())
    let frac = cents % 100
    return "$\(cents / 100)." + (frac < 10 ? "0\(frac)" : "\(frac)")
}

func pad(_ s: borrowing String, _ width: Int) -> String {
    s.count >= width ? copy s : s + String(repeating: " ", count: width - s.count)
}

func inventoryReport(_ doc: borrowing JSON) {
    print("== inventory report ==")
    let list: [Item]
    do {
        list = try items(of: doc)
    } catch {
        print("error:", error)
        return
    }
    for item in borrow list {
        let stock = item.qty == 0 ? "out of stock" : "\(item.qty) in stock"
        print(pad(item.sku, 7) + pad(item.name, 18) + pad(money(item.price), 9) + stock)
    }
    let total = list.reduce(0.0) { $0 + $1.value }
    print("stock value:", money(total))
    var byKind: [String: Int] = [:]
    for item in borrow list {
        byKind[copy item.kind, default: 0] += item.qty
    }
    for kind in byKind.keys.sorted() {
        print("  \(kind): \(byKind[kind]!)")
    }
    let priciest = list.max { $0.price < $1.price }!
    print("priciest:", priciest.name)
}

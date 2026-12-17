// Rendering a text table: column widths from the data, left/right alignment, padding with
// String(repeating:count:), a separator row, and a totals line.
// Ownership: the rows are scanned once as a `copy` before rendering (valid Swift 5.9+).
enum Align {
    case left, right
}

struct Column {
    let title: String
    let align: Align
}

func pad(_ s: String, _ width: Int, _ align: Align) -> String {
    let fill = String(repeating: " ", count: max(0, width - s.count))
    switch align {
    case .left: return s + fill
    case .right: return fill + s
    }
}

func render(_ columns: [Column], _ rows: [[String]]) -> [String] {
    var widths = columns.map { $0.title.count }
    for row in copy rows {
        for (i, cell) in row.enumerated() {
            widths[i] = max(widths[i], cell.count)
        }
    }
    func line(_ cells: [String]) -> String {
        var parts: [String] = []
        for (i, c) in cells.enumerated() {
            parts.append(pad(c, widths[i], columns[i].align))
        }
        return "| " + parts.joined(separator: " | ") + " |"
    }
    var out = [line(columns.map { $0.title })]
    out.append("|" + widths.map { String(repeating: "-", count: $0 + 2) }.joined(separator: "+") + "|")
    for row in rows {
        out.append(line(row))
    }
    return out
}

let items: [(String, Int, Int)] = [
    ("Widget", 4, 250),
    ("Gadget extra long", 1, 12_999),
    ("Nut", 120, 5),
    ("Café crème", 2, 375),
]

func money(_ cents: Int) -> String {
    let r = cents % 100
    return "\(cents / 100)." + (r < 10 ? "0" : "") + "\(r)"
}

var rows: [[String]] = items.map { [$0.0, String($0.1), money($0.2), money($0.1 * $0.2)] }
let total = items.reduce(0) { $0 + $1.1 * $1.2 }
rows.append(["TOTAL", String(items.reduce(0) { $0 + $1.1 }), "", money(total)])
let columns = [
    Column(title: "Item", align: .left),
    Column(title: "Qty", align: .right),
    Column(title: "Price", align: .right),
    Column(title: "Amount", align: .right),
]
for line in render(columns, rows) {
    print(line)
}
print(pad("x", 3, .right) + "|" + pad("toolong", 3, .left) + "|")

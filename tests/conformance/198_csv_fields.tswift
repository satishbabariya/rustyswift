// String processing: a CSV line splitter that honours double-quoted fields with embedded
// commas and doubled quotes, followed by column statistics and right-aligned output.
// Ownership: the table is iterated with `for ... in copy table` (valid Swift 5.9+).
func splitCSV(_ line: String) -> [String] {
    var fields: [String] = []
    var current = ""
    var inQuotes = false
    var pendingQuote = false
    for ch in line {
        if pendingQuote {
            pendingQuote = false
            if ch == "\"" {
                current.append("\"")
                continue
            }
            inQuotes = false
        }
        if inQuotes {
            if ch == "\"" {
                pendingQuote = true
            } else {
                current.append(ch)
            }
        } else if ch == "\"" {
            inQuotes = true
        } else if ch == "," {
            fields.append(current)
            current = ""
        } else {
            current.append(ch)
        }
    }
    fields.append(current)
    return fields
}

func leftPad(_ s: String, _ width: Int) -> String {
    let n = s.count
    return n >= width ? s : String(repeating: " ", count: width - n) + s
}

let rows = [
    "name,city,score",
    "Ann,\"Paris, FR\",91",
    "\"Bob \"\"B\"\" Jr\",Oslo,78",
    "Cy,,85",
    "\"Dee\",\"Rome\",100",
]

var table: [[String]] = []
for r in rows {
    table.append(splitCSV(r))
}
for fields in copy table {
    print(fields.count, fields.joined(separator: "|"))
}
var widths = [0, 0, 0]
for fields in copy table {
    for (i, f) in fields.enumerated() {
        widths[i] = max(widths[i], f.count)
    }
}
print(widths)
for fields in copy table {
    var cells: [String] = []
    for (i, f) in fields.enumerated() {
        cells.append(leftPad(f, widths[i]))
    }
    print("[" + cells.joined(separator: "] [") + "]")
}
let scores = table.dropFirst().compactMap { Int($0[2]) }
print(scores.reduce(0, +), scores.max()!, scores.min()!)
let emptyCities = table.filter { $0[1].isEmpty }.map { $0[0] }
print(emptyCities)

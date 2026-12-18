// A CSV report tool: reads lines from stdin, aggregates, prints a table.
struct Row {
    let region: String
    let product: String
    let units: Int
    let price: Double
    var revenue: Double { Double(units) * price }
}

enum ParseError: Error { case columns(Int, Int), number(Int, String) }

func parseLine(_ line: String, _ n: Int) throws -> Row {
    let cols = line.split(separator: ",", omittingEmptySubsequences: false).map { String($0.trim()) }
    guard cols.count == 4 else { throw ParseError.columns(n, cols.count) }
    guard let u = Int(cols[2]) else { throw ParseError.number(n, String(cols[2])) }
    guard let p = Double(cols[3]) else { throw ParseError.number(n, String(cols[3])) }
    return Row(region: String(cols[0]), product: String(cols[1]), units: u, price: p)
}

var rows: [Row] = []
var errors: [String] = []
var n = 0
while let line = readLine() {
    n += 1
    if n == 1 || line.isEmpty { continue }
    do {
        rows.append(try parseLine(line, n))
    } catch ParseError.columns(let ln, let c) {
        errors.append("line \(ln): expected 4 columns, got \(c)")
    } catch ParseError.number(let ln, let s) {
        errors.append("line \(ln): bad number '\(s)'")
    } catch {
        errors.append("line \(n): \(error)")
    }
}

func pad(_ s: String, _ w: Int) -> String { s.count >= w ? s : s + String(repeating: " ", count: w - s.count) }
func lpad(_ s: String, _ w: Int) -> String { s.count >= w ? s : String(repeating: " ", count: w - s.count) + s }

let byRegion = Dictionary(grouping: rows, by: \.region)
print(pad("region", 8) + lpad("units", 7) + lpad("revenue", 10))
for region in byRegion.keys.sorted() {
    let rs = byRegion[region]!
    let units = rs.reduce(0) { $0 + $1.units }
    let rev = rs.map(\.revenue).reduce(0, +)
    print(pad(region, 8) + lpad(String(units), 7) + lpad("\(rev, format: ".2")", 10))
}
let top = rows.max { $0.revenue < $1.revenue }
if let t = top { print("top: \(t.product) in \(t.region) (\(t.revenue))") }
let products = Set(rows.map(\.product)).sorted()
print("products: \(products.joined(separator: ", "))")
for e in errors { print("warning: \(e)") }
print("args: \(CommandLine.arguments.count)")

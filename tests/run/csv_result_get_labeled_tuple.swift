// bank statement CSV parse from stdin-like string, error handling with Result, mapping/grouping by month
struct Txn { let date: (y: Int, m: Int, d: Int); let amount: Int; let memo: String }
enum ParseError: Error, CustomStringConvertible { case fields(Int, line: Int), date(String), amount(String)
    var description: String { switch self { case let .fields(n, l): "line \(l): \(n) fields"; case .date(let s): "bad date \(s)"; case .amount(let s): "bad amount \(s)" } } }
func parse(_ line: Substring, _ no: Int) -> Result<Txn, ParseError> {
    let f = line.split(separator: ",", omittingEmptySubsequences: false).map { $0.trimmingPrefix(" ") }
    guard f.count == 3 else { return .failure(.fields(f.count, line: no)) }
    let ds = f[0].split(separator: "-").compactMap { Int($0) }
    guard ds.count == 3 else { return .failure(.date(String(f[0]))) }
    guard let amt = Int(f[1]) else { return .failure(.amount(String(f[1]))) }
    return .success(Txn(date: (ds[0], ds[1], ds[2]), amount: amt, memo: String(f[2])))
}
let csv = """
2024-01-05, -1200, rent
2024-01-09, 3000, salary
2024-02-01, -45, coffee, extra
2024-02-03, -60, groceries
2024-0x-10, 5, oops
2024-02-15, abc, broken
2024-03-01, -1200, rent
"""
let results = csv.split(separator: "\n").enumerated().map { parse($1, $0 + 1) }
let txns = results.compactMap { try? $0.get() }
let errors = results.compactMap { r -> String? in if case .failure(let e) = r { return e.description }; return nil }
print(txns.count, errors)
let byMonth = Dictionary(grouping: txns, by: { $0.date.m }).mapValues { $0.reduce(0) { $0 + $1.amount } }
print(byMonth.sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" })
let running = txns.reduce(into: [Int]()) { $0.append(($0.last ?? 0) + $1.amount) }
print(running, txns.max { abs($0.amount) < abs($1.amount) }!.memo, txns.filter { $0.memo == "rent" }.map(\.date.m))

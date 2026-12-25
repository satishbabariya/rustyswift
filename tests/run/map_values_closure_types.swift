struct Employee { let name: String; let dept: String; let salary: Double; let manager: String? }
let staff = [Employee(name: "Ann", dept: "eng", salary: 120, manager: nil), Employee(name: "Bo", dept: "eng", salary: 95, manager: "Ann"),
             Employee(name: "Cy", dept: "ops", salary: 70, manager: "Ann"), Employee(name: "Di", dept: "ops", salary: 80, manager: "Cy")]
let byDept = Dictionary(grouping: staff, by: \.dept).mapValues { $0.map(\.salary).reduce(0, +) }
print(byDept.sorted { $0.key < $1.key }.map { "\($0.key): \($0.value)" })
let reports = Dictionary(grouping: staff.filter { $0.manager != nil }, by: { $0.manager! }).mapValues { $0.map(\.name).sorted() }
print(reports.keys.sorted().map { "\($0) -> \(reports[$0]!)" })
func chain(_ n: String) -> [String] { guard let m = staff.first(where: { $0.name == n })?.manager else { return [n] }; return [n] + chain(m) }
print(chain("Di").joined(separator: " < "))
let top = staff.sorted { ($0.dept, -$0.salary) < ($1.dept, -$1.salary) }.map(\.name)
print(top, staff.map(\.salary).max() ?? 0, String(format2: staff.count))
let raise = staff.map { e in Employee(name: e.name, dept: e.dept, salary: e.salary * (e.dept == "ops" ? 1.1 : 1.0), manager: e.manager) }
print(raise.filter { $0.dept == "ops" }.map { ($0.salary * 10).rounded() / 10 })
extension String { init(format2 v: Int) { self = "n=\(v)" } }
let (hi, lo) = staff.reduce((0.0, Double.infinity)) { (max($0.0, $1.salary), min($0.1, $1.salary)) }
print(hi, lo, staff.lazy.map(\.name).first { $0.hasPrefix("C") } ?? "-")
struct E2 { let d: String; let s: Double }
let st = [E2(d: "a", s: 1.5), E2(d: "a", s: 2)]
let g1 = Dictionary(grouping: st, by: { $0.d }).mapValues { $0.map(\.s).reduce(0, +) }
print(g1)
let g2 = Dictionary(grouping: st, by: \.d).mapValues { $0.map(\.s).reduce(0, +) }
print(g2)

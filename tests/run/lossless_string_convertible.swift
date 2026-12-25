struct Version: Comparable, CustomStringConvertible, LosslessStringConvertible {
  let parts: [Int]
  init?(_ s: String) { let ps = s.split(separator: ".").map { Int($0) }; guard !ps.isEmpty, ps.allSatisfy({ $0 != nil }) else { return nil }; parts = ps.map { $0! } }
  static func < (a: Version, b: Version) -> Bool {
    for (x, y) in zip(a.parts, b.parts) where x != y { return x < y }
    return a.parts.count < b.parts.count
  }
  var description: String { parts.map(String.init).joined(separator: ".") }
}
let vs = ["1.2.10", "1.2.9", "1.10", "x.1", "2", "1.2"].compactMap(Version.init)
print(vs.sorted(), vs.max()!, Version("1.0")! < Version("1.0.1")!)
let latest = Dictionary(grouping: vs, by: { $0.parts[0] }).mapValues { $0.max()! }
print(latest.sorted { $0.key < $1.key }.map { "\($0.key): \($0.value)" })
print(vs.map(String.init(describing:)).joined(separator: " | "))
struct Celsius: LosslessStringConvertible { let v: Double
  init(value v: Double) { self.v = v }
  init?(_ d: String) { guard d.hasSuffix("C"), let v = Double(d.dropLast()) else { return nil }; self.v = v }
  var description: String { "\(v)C" } }
func parseAllC<T: LosslessStringConvertible>(_ xs: [String], as t: T.Type) -> [T] { xs.compactMap { T($0) } }
print(parseAllC(["12.5C", "x", "3C"], as: Celsius.self))
func roundTripC<T: LosslessStringConvertible & CustomStringConvertible>(_ x: T) -> Bool { T(x.description)?.description == x.description }
print(roundTripC(Celsius(value: 4)))
func p<T: LosslessStringConvertible>(_ s: String, _ t: T.Type) -> T? { T(s) }
print(p("12", Int.self) as Any, p("x", Int.self) as Any, p("2.5", Double.self)!, p("true", Bool.self)!, p("hi", String.self)!)

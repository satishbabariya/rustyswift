struct Version: Comparable, Hashable, CustomStringConvertible, ExpressibleByStringLiteral {
    let parts: [Int]
    init(stringLiteral s: String) { parts = s.split(separator: ".").map { Int($0) ?? 0 } }
    static func < (l: Version, r: Version) -> Bool {
        for (a, b) in zip(l.parts, r.parts) where a != b { return a < b }
        return l.parts.count < r.parts.count
    }
    var description: String { parts.map(String.init).joined(separator: ".") }
}
let vs: [Version] = ["1.10", "1.2", "1.2.1", "0.9"]
print(vs.sorted(), vs.max()!, Set(vs + ["1.2"]).count, ("1.2" as Version) < "1.10")
enum Priority: Int, Comparable, CaseIterable { case low = 1, mid, high
    static func < (a: Priority, b: Priority) -> Bool { a.rawValue < b.rawValue } }
struct Todo: Identifiable { let id = UUIDish.next(); let title: String; let pri: Priority }
enum UUIDish { static var n = 0; static func next() -> Int { n += 1; return n } }
let tasks = [Todo(title: "a", pri: .low), Todo(title: "b", pri: .high), Todo(title: "c", pri: .mid), Todo(title: "d", pri: .high)]
let grouped = Dictionary(grouping: tasks, by: \.pri)
for p in Priority.allCases.reversed() { print(p, grouped[p, default: []].map(\.title), grouped[p]?.map(\.id) ?? []) }
print(tasks.sorted { ($0.pri, $1.id) > ($1.pri, $0.id) }.map(\.title), Priority(rawValue: 2)!, Priority(rawValue: 9) == nil)
class Vehicle { func name() -> String { "v" } }
class Bike: Vehicle { override func name() -> String { "bike" } }
class Car: Vehicle { override func name() -> String { "car" } }
func bikes() -> [Bike] { [Bike(), Bike()] }
let a: [Vehicle] = bikes()
let b: [Vehicle] = bikes() + [Car()]
let c: [Vehicle] = bikes() + [Car()].map { $0 }
print(a.map { $0.name() }, b.map { $0.name() }, c.count)
protocol Figure { var area: Double { get } }
struct Sq: Figure { let s: Double; var area: Double { s * s } }
struct Ci: Figure { let r: Double; var area: Double { 3 * r * r } }
let sqs = [Sq(s: 1), Sq(s: 2)]
let all: [any Figure] = sqs + [Ci(r: 1)]
let more: [any Figure] = sqs.map { Sq(s: $0.s * 2) } + [Ci(r: 2)]
var acc: [any Figure] = []
acc += sqs
print(all.map(\.area), more.map(\.area), acc.count)

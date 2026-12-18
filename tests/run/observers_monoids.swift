protocol Observer: AnyObject { func notify(_ event: String) }
final class Logger: Observer {
    var lines: [String] = []
    func notify(_ event: String) { lines.append("[log] \(event)") }
}
final class Counter: Observer {
    private(set) var n = 0
    func notify(_ event: String) { n += 1 }
}
final class Bus {
    private var observers: [ObjectIdentifier: Observer] = [:]
    func subscribe(_ o: Observer) { observers[ObjectIdentifier(o)] = o }
    func unsubscribe(_ o: Observer) { observers.removeValue(forKey: ObjectIdentifier(o)) }
    func emit(_ e: String) { for o in observers.values { o.notify(e) } }
}
let bus = Bus(), log = Logger(), cnt = Counter()
bus.subscribe(log); bus.subscribe(cnt)
bus.emit("start"); bus.unsubscribe(log); bus.emit("tick")
print(log.lines, cnt.n)

protocol Describable { var summary: String { get } }
extension Describable { var summary: String { "<\(Self.self)>" } }
extension Int: Describable {}
struct Point: Describable { var x = 0, y = 0; var summary: String { "(\(x), \(y))" } }
func show(_ xs: [any Describable]) -> String { xs.map(\.summary).joined(separator: " ") }
print(show([1, Point(x: 1, y: 2)]))
func makeShape(round: Bool) -> some Describable { Point(x: round ? 1 : 0) }
print(makeShape(round: true).summary)

protocol Monoid { static var empty: Self { get }; static func combine(_ a: Self, _ b: Self) -> Self }
extension String: Monoid { static var empty: String { "" }; static func combine(_ a: String, _ b: String) -> String { a + b } }
extension Array: Monoid { static var empty: Array { [] }; static func combine(_ a: Array, _ b: Array) -> Array { a + b } }
func concatAll<M: Monoid>(_ xs: [M]) -> M { xs.reduce(M.empty, M.combine) }
print(concatAll(["a", "b", "c"]), concatAll([[1], [2, 3]]))

struct Temperature: Comparable, CustomStringConvertible {
    var celsius: Double
    static func < (a: Self, b: Self) -> Bool { a.celsius < b.celsius }
    var description: String { "\(celsius)°C" }
}
let temps = [Temperature(celsius: 21.5), Temperature(celsius: -3), Temperature(celsius: 30)]
print(temps.sorted(), temps.min()!, temps.max()!)
print(temps.contains { $0 > Temperature(celsius: 25) })

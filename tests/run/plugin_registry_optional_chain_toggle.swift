protocol Plugin: AnyObject { var name: String { get }; var enabled: Bool { get set }; func run(_ input: String) -> String }
extension Plugin { func runIfEnabled(_ s: String) -> String { enabled ? run(s) : s } }
final class Upper: Plugin { let name = "upper"; var enabled = true; func run(_ s: String) -> String { s.uppercased() } }
final class Reverse: Plugin { let name = "reverse"; var enabled = true; func run(_ s: String) -> String { String(s.reversed()) } }
final class Counter: Plugin { let name = "counter"; var enabled = false; private(set) var calls = 0
    func run(_ s: String) -> String { calls += 1; return "\(s)#\(calls)" } }
final class Registry {
    private var plugins: [String: any Plugin] = [:]
    private var order: [String] = []
    func register(_ p: any Plugin) { if plugins[p.name] == nil { order.append(p.name) }; plugins[p.name] = p }
    func toggle(_ n: String) { plugins[n]?.enabled.toggle() }
    func process(_ s: String) -> String { order.compactMap { plugins[$0] }.reduce(s) { $1.runIfEnabled($0) } }
    func find<T: Plugin>(_ t: T.Type) -> T? { plugins.values.lazy.compactMap { $0 as? T }.first }
}
let r = Registry(); let c = Counter()
let ps: [any Plugin] = [Upper(), Reverse(), c]; ps.forEach(r.register)
print(r.process("abc"))
r.toggle("counter"); r.toggle("upper")
print(r.process("abc"), r.process("xy"), c.calls, r.find(Counter.self)?.calls ?? -1, r.find(Upper.self)?.enabled ?? true)

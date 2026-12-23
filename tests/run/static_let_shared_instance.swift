final class Bus {
    static let shared = Bus()
    private(set) var log: [String] = []
    func emit(_ s: String) { log.append(s) }
}
Bus.shared.emit("a")
Bus.shared.emit("b")
print(Bus.shared.log)
enum P: Int, CaseIterable { case a, b }
print(P.allCases, [P.a])
final class Pool { var n = 0 }
struct Holder { static let bus = Pool(); static var count = 0 }
Holder.bus.n += 1
Holder.bus.n += 1
Holder.count += 3
print(Holder.bus.n, Holder.count)
final class Tank { var n = 0 }
protocol HasTank { static var bus: Tank { get } }
struct Depot: HasTank { static let bus = Tank() }
func use<T: HasTank>(_ t: T.Type) { T.bus.n += 1 }
use(Depot.self); use(Depot.self)
print(Depot.bus.n)

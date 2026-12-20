// A protocol that declares one initializer requirement twice: the helpers the lowering adds for
// it (`__ts_rc_init__slow`) are named as the requirement, `init(slow:)`.
// error: the name `init(slow:)` is defined multiple times
// not-error: __ts_
protocol Risky {
    init(slow: Int) async
    init(slow: Int) async
    var v: Int { get }
}
final class F: Risky {
    let v: Int
    init(slow: Int) async { v = slow * 10 }
}
func sl<T: Risky>(_ t: T.Type, _ n: Int) async -> Int { await T(slow: n).v }
print(await sl(F.self, 2))

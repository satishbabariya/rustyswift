// `T()` for an initializer of a protocol extension, and for a requirement
protocol Counter { init(count: Int); var count: Int { get } }
extension Counter { init() { self.init(count: 7) } }
struct A: Counter { var count: Int }
func make<T: Counter>(_ t: T.Type) -> T { T() }
func two<T: Counter>() -> [T] { [T(), T(count: 2)] }
let xs: [A] = two()
print(make(A.self).count, A().count, xs.map { $0.count })
protocol Q { init(); var v: Int { get } }
struct S2: Q { var v = 3; init() {} }
final class K2: Q { var v = 4; init() {} }
func f2<T: Q>() -> T { T() }
let s2: S2 = f2()
let k2: K2 = f2()
print(s2.v, k2.v)

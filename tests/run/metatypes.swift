struct P {}
print(Int.self, P.self, [Int].self)
let t = String.self
print("\(t)")
protocol D {}
extension D { var name: String { "\(Self.self)" } }
extension P: D {}
print(P().name)
func make<T: Equatable>(_ t: T.Type, _ v: T) -> [T] { [v, v] }
print(make(Int.self, 3))
extension P: Equatable {}
print(make(P.self, P()).count)

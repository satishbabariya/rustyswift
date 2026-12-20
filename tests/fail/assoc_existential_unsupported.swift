// error: 'any Keyed' is not supported in rustyswift
// error: passing a value of type 'any Shape' for a generic parameter is not supported in rustyswift
// not-error: E0277
protocol Keyed { associatedtype Key: Hashable; var key: Key { get } }
struct K: Keyed { var key: Int { 1 } }
let k: any Keyed = K()
print(k.key)
protocol Shape { var area: Double { get }; func same(as other: Self) -> Bool }
struct Sq: Shape { var s: Double; var area: Double { s * s }; func same(as other: Sq) -> Bool { s == other.s } }
func describe<T: Shape>(_ x: T) -> String { "\(x.area) \(x.same(as: x))" }
let s: any Shape = Sq(s: 2)
print(describe(s))

// A static or initializer requirement is a member of the type, not of a value, as in Swift.
protocol Shape { init(size: Int); static func unit() -> Self; static var kind: String { get }; var area: Int { get } }
struct Sq: Shape { let s: Int; init(size: Int) { s = size }; static func unit() -> Sq { Sq(size: 1) }; static var kind: String { "square" }; var area: Int { s * s } }
let s: any Shape = Sq(size: 2)
print(s.kind)
let u = s.unit()
let v = s.init(size: 3)
let q = Sq(size: 1)
print(q.kind)
// error: static member 'kind' cannot be used on instance of type 'any Shape'
// error: static member 'unit' cannot be used on instance of type 'any Shape'
// error: 'init' is a member of the type; use 'type(of: ...)' to initialize a new object of the same dynamic type
// error: static member 'kind' cannot be used on instance of type 'Sq'

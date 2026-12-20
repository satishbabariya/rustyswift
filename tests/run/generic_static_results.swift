// Members of the result of a generic parameter's static requirements: `T.make().v`, `T.zero.v`
protocol Maker {
    static func make() -> Self
    var v: Int { get }
    static var zero: Self { get }
}
struct A: Maker {
    var v: Int
    static func make() -> A { A(v: 1) }
    static var zero: A { A(v: 0) }
}
func build<T: Maker>(_ t: T.Type) -> Int {
    T.make().v + T.zero.v + t.make().v
}
func twice<T: Maker>(_: T.Type) -> [Int] {
    let x = T.make()
    return [x.v, T.make().v * 2]
}
print(build(A.self), twice(A.self))

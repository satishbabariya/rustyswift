// error: 'any Fixed' is not supported in rustyswift
// error: member 'put' of 'any Bin' is not supported in rustyswift: it is generic
// error: passing a value of type 'any Bin' for a generic parameter is not supported in rustyswift
// error: passing a value of type 'any Maker' for a generic parameter is not supported in rustyswift
// error: 'any Identifiable' is not supported in rustyswift
// not-error: E0277
// not-error: E0405
protocol Base { associatedtype Item }
protocol Fixed: Base where Item == [Self] { var n: Int { get } }
struct F: Fixed { typealias Item = [F]; var n: Int { 1 } }
let f: any Fixed = F()
print(f.n)
protocol Bin { associatedtype Item; func put<T>(_ x: T) -> Int; var size: Int { get } }
struct B: Bin { typealias Item = Int; func put<T>(_ x: T) -> Int { 1 }; var size: Int { 0 } }
func size<T: Bin>(_ b: T) -> Int { b.size }
let b: any Bin = B()
print(b.put(3), size(b))
protocol Maker { static func make() -> Self; var v: Int { get } }
struct M: Maker { static func make() -> M { M() }; var v: Int { 2 } }
func remake<T: Maker>(_ x: T) -> Int { T.make().v }
let m: any Maker = M()
print(remake(m))
struct U: Identifiable { var id: Int }
let u: any Identifiable = U(id: 1)
print(u.id)

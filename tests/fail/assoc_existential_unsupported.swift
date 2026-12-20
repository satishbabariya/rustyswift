// error: 'any Fixed' is not supported in rustyswift
// error: member 'put' of 'any Bin' is not supported in rustyswift: it is generic
// error: passing a value of type 'any Bin' for a generic parameter is not supported in rustyswift
// error: 'any Node<Int>' is not supported in rustyswift: protocol 'Node' is class-constrained and has primary associated types
// not-error: E0277
// not-error: E0405
protocol Base { associatedtype Item }
protocol Fixed: Base where Item == [Self] { var n: Int { get } }
struct F: Fixed { typealias Item = [F]; var n: Int { 1 } }
let f: any Fixed = F()
print(f.n)
protocol Bin { associatedtype Item; func put<T: Hashable>(_ x: T) -> Int; var size: Int { get } }
struct B: Bin { typealias Item = Int; func put<T: Hashable>(_ x: T) -> Int { 1 }; var size: Int { 0 } }
func size<T: Bin>(_ b: T) -> Int { b.size }
let b: any Bin = B()
print(b.put(3), size(b))
protocol Node<Payload>: AnyObject { associatedtype Payload; var payload: Payload { get } }
final class Leaf: Node { var payload = 1 }
let n: any Node<Int> = Leaf()
print(n.payload)

// a 'throws' requirement taking 'Self', called on a class inside 'try'
struct Oops: Error {}
protocol Maker: AnyObject {
    func check(_ o: Self) throws -> Bool
}
final class A: Maker {
    let name: String
    init(_ n: String) { name = n }
    func check(_ o: A) throws -> Bool { if o.name.isEmpty { throw Oops() }; return o.name == name }
}
class B: Maker {
    func check(_ o: B) throws -> Bool { o === self }
}
do { _ = try A("x").check(A("")) } catch { print("caught") }
let b: B = B()
print(try b.check(B()))

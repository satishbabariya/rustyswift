protocol Named { static var kind: String { get } }
protocol Animal: Named { var name: String { get } }
struct Dog: Animal { static let kind = "dog"; let name: String }
final class Cat { static let kind = "cat"; let name = "tom" }
extension Cat: Animal {}
enum Bird: Named { case a; static let kind = "bird" }
func k<T: Named>(_ t: T.Type) -> String { T.kind }
func describe<A: Animal>(_ a: A) -> String { "\(A.kind):\(a.name)" }
print(k(Dog.self), k(Cat.self), k(Bird.self), describe(Dog(name: "rex")), describe(Cat()), Dog.kind, Cat.kind + Bird.kind)
protocol Sided { static var sides: Int { get } }
struct SA: Sided { static let sides: Int = 3 }
struct SB: Sided { static let sides = 4 }
func f<S: Sided>(_ s: S.Type) -> Int { S.sides }
print(f(SA.self), f(SB.self), SA.sides, SB.sides)

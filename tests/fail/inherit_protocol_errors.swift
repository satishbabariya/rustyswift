// error: the conformance of a class in a hierarchy to 'Sequence' is not supported in rustyswift yet
// not-error: which a superclass declares before adopting it
// error: 'Box' conforms to 'Maker': a static requirement whose type mentions 'Self' ('make') met by a class in a hierarchy is not supported in rustyswift yet
// error: 'Animal' is not convertible to 'Dog'; did you mean to use 'as!' to force downcast?
// error: a generic constraint to 'Puppy', a class without subclasses, is not supported in rustyswift
// not-error: __Class
protocol Speaker { func speak() -> String }
protocol Maker { static func make() -> Self }

class Animal: Sequence {
    let n: Int
    init(n: Int) { self.n = n }
    func speak() -> String { "..." }
}
// `speak` is a member of `Animal` before `Dog` adopts `Speaker`
class Dog: Animal, Speaker {
    override func speak() -> String { "woof" }
}
final class Puppy: Dog {}
class Box: Maker {
    static func make() -> Self { fatalError() }
}
class Crate: Box {}

let a: Animal = Dog(n: 1)
let d = a as Dog
func f<T: Puppy>(_ t: T) {}

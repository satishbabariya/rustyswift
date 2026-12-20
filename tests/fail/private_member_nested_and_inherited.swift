// A nested type's private member is not visible in the enclosing type; a superclass's is not
// visible in a subclass; a protocol extension's is not visible in a conforming type.
// error: 'secret' is inaccessible due to 'private' protection level
// error: 'h' is inaccessible due to 'private' protection level
// error: 'n' is inaccessible due to 'private' protection level
// error: 'shout' is inaccessible due to 'private' protection level
// not-error: 'show'
struct Outer {
    struct Inner {
        private var secret = 1
        func show() -> Int { secret }
    }
    func peek(_ i: Inner) -> Int { i.secret + i.show() }
}
class A {
    private func h() -> Int { 1 }
    private var n = 2
}
class B: A {
    func g() -> Int { h() + self.n }
}
protocol Named { var name: String { get } }
extension Named {
    private func shout() -> String { name.uppercased() }
}
struct P: Named {
    var name = "ada"
    func loud() -> String { shout() }
}
print(Outer().peek(Outer.Inner()), B().g(), P().loud())

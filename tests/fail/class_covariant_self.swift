// error: covariant 'Self' or 'Self?' can only appear at the top level of method result type
// Swift's rule: in a class, `Self` is the whole result of a method or `Self?`, not inside
// another type.
class Shape {
    func many() -> [Self] { [self] }
}
class Fine {
    func copy() -> Self { self }
    func maybe() -> Self? { nil }
}
print(Shape().many().count, Fine().copy() === Fine())

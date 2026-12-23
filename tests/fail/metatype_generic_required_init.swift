// error: constructing an object through a metatype with a generic 'required' initializer is not supported in rustyswift yet
// What rustyswift does not support yet (#553): Swift compiles it. A generic `required init` is
// called on a class (`Tri(from: 1)`), not through a metatype value.
class Shape {
    required init() {}
    required init<T>(from t: T) {}
}
class Tri: Shape {}
print(Tri(from: 1) is Tri)
let t: Shape.Type = Tri.self
print(t.init(from: 1))

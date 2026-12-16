// error: heterogeneous collection literal could only be inferred to '[AnyObject]'
// not-error: __Class
class Animal {
    init() {}
}
final class Dog: Animal {
    override init() { super.init() }
}
final class Car {
    init() {}
}
let xs = [Dog(), Car()]
print(xs.count)

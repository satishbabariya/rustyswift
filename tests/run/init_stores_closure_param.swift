// An initializer that stores an `@escaping` closure parameter and also calls it; a struct
// that holds such a struct (no `Debug` for either: they hold a closure)
struct Validator<T> {
    let check: (T) -> Bool
    var lastResult: Bool
    init(_ first: T, _ check: @escaping (T) -> Bool) {
        self.check = check
        lastResult = check(first)
    }
}
struct Form { var age: Validator<Int> }
var f = Form(age: Validator(3, { $0 > 1 }))
print(f.age.lastResult, f.age.check(0))
f.age.lastResult = f.age.check(10)
print(f.age.lastResult)

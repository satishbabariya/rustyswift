// error: static stored properties not supported in generic types
// As in Swift, a generic type has no `static var` (#241).
struct Box<T> {
    var value: T
    static var made = 0
}
print(Box(value: 1).value)

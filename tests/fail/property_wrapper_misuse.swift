// error: property wrapper type 'Labeled' does not contain a non-static property named 'wrappedValue'
// error: property wrapper can only be applied to a 'var'
// error: property wrapper cannot be applied to a computed property
// error: property 'cached' with a wrapper cannot also be lazy
// error: property wrapper can only apply to a single variable
// error: property 'level' declared inside a protocol cannot have a wrapper
// error: a capture list cannot capture the wrapped variable `count`
@propertyWrapper
struct Labeled {
    var value: Int
}

@propertyWrapper
struct Box<T> {
    var wrappedValue: T
}

protocol Gauge {
    @Box var level: Int { get }
}

struct Settings {
    @Box static let name = "app"
}

func locals() {
    @Box let fixed = 1
    @Box var computed: Int { 5 }
    @Box lazy var cached = 3
    @Box var (a, b) = (1, 2)
    @Box var count = 0
    let show = { [count] in print(count) }
    show()
    print(fixed, computed, cached, a, b)
}

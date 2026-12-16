// #116: closure parameter and result types through generic functions and methods
final class Ref<T> {
    var value: T
    init(_ v: T) { value = v }
    func map<U>(_ f: (T) -> U) -> Ref<U> { Ref<U>(f(value)) }
}

func twice<T>(_ value: inout T, _ f: (T) -> T) {
    value = f(f(copy value))
}

func apply<T>(_ x: T, _ f: (T) -> T) -> T { f(x) }

let r = Ref(10)
let s = r.map { "v\($0)" }
s.value += "!"
let n = r.map { $0 * 2 }
n.value += 1
print(s.value, n.value)

var label = "a"
twice(&label) { $0 + $0 }
var nums = [3, 1, 2]
twice(&nums) { $0.map { $0 + 1 } }
var count = 5
twice(&count) { $0 * 3 }
print(label, nums, count)
print(apply("ab") { $0 + $0 + "!" }, apply([1, 2]) { $0 + $0 })

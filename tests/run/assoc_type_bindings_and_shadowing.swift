protocol P { associatedtype Value; associatedtype Pair; var value: Value { get }; func pair() -> Pair }
extension P { func both(_ v: Value) -> (Value, Value) { (value, v) } }
struct S: P {
    typealias Pair = (Value, Int)
    typealias Value = Double
    var value: Double
    func pair() -> Pair { (value, 1) }
    func identity<Value>(_ x: Value) -> Value { x }
}
let s = S(value: 1.5)
let r = s.identity("x")
print(r + "y", s.both(2), s.pair())

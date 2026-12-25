protocol P { init?(_ value: Double) }
struct H: P { let v: Double; init?(_ value: Double) { if value < 0 { return nil }; v = value } }
func make<T: P>() -> T? { T(1) }
let h: H? = make(); print(h!.v)
func consume<U: CustomStringConvertible>(_ x: U) -> String { x.description }
func forward<T: LosslessStringConvertible>(_ x: T) -> String { consume(x) + "!" }
print(forward(42), forward("hi"))

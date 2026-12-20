// Overloads that differ only by result type need a context that chooses one, as in Swift.
func value() -> Int { 1 }
func value() -> String { "s" }
func conv(_ x: Int) -> Int { x }
func conv(_ x: Int) -> String { "s" }
func pair(_ x: Int, y: Int) -> Int { x + y }
func pair(_ x: Int, y: Int) -> String { "\(x)\(y)" }
struct S {
    func get() -> Int { 1 }
    func get() -> String { "a" }
    static func make() -> Int { 2 }
    static func make() -> String { "b" }
}
let s = S()
let a = value()
let b = conv(1)
let c = pair(1, y: 2)
let d = s.get()
let e = S.make()
let f: Double = value()
let g: Bool = s.get()
// error: ambiguous use of 'value()'
// error: ambiguous use of 'conv'
// error: ambiguous use of 'pair(_:y:)'
// error: ambiguous use of 'get()'
// error: ambiguous use of 'make()'
// error: no 'value' candidates produce the expected contextual result type 'Double'
// error: no 'get' candidates produce the expected contextual result type 'Bool'

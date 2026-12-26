class Shape { func area() -> Double { 0 } }
class Circle: Shape { let r: Double; init(r: Double) { self.r = r } }
class Sq: Shape { let s: Double; init(s: Double) { self.s = s } }
let shapes: [Shape] = [Circle(r: 1), Sq(s: 2), Shape()]
func make(_ i: Int) -> Shape { shapes[i] }
for i in 0..<3 {
    switch shapes[i] { case let c as Circle: print("circle", c.r); case let q as Sq: print("sq", q.s); default: print("plain") }
}
let d: String = switch make(1) { case is Circle: "c"; case let q as Sq: "q\(q.s)"; default: "-" }
print(d)
let anys: [Any] = [1, "two", 3.0]
for i in anys.indices { switch anys[i] { case let n as Int: print("int", n); case let s as String: print("str", s); default: print("other") } }

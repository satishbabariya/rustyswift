// `Any`: a box of any value, and dynamic casts out of it (to types, protocols, classes)
protocol Shape { func area() -> Double }
struct Point { var x: Int; var y: Int }
struct Square: Shape { var side: Double; func area() -> Double { side * side } }
final class Node: Shape { var v: Int; init(v: Int) { self.v = v }; func area() -> Double { Double(v) } }
enum Color { case red, green }
class Animal { func speak() -> String { "..." } }
class Dog: Animal { override func speak() -> String { "woof" } }
class Cat: Animal { override func speak() -> String { "meow" } }
struct Wrapper { var payload: Any; var tag: String }

let items: [Any] = [1, "two", 3.5, Point(x: 1, y: 2), Square(side: 2), Node(v: 4), Color.green, [1, 2], true]
for item in items {
    switch item {
    case let i as Int: print("Int", i)
    case let s as String: print("String", s)
    case let d as Double: print("Double", d)
    case let p as Point: print("Point", p.x, p.y)
    case let s as any Shape: print("Shape", s.area())
    case is Color: print("a color")
    case let a as [Int]: print("ints", a.count)
    default: print("other", item)
    }
}
print(items[0], items[1], items[7])
var dict: [String: Any] = ["name": "Ann", "age": 41]
dict["tall"] = true
if let age = dict["age"] as? Int { print("age", age + 1) }
if let n = dict["name"] as? String { print("name", n) }
print(dict["tall"] is Bool, dict["missing"] is Bool)
// an existential put in an `Any` is the value it holds
let anyShape: any Shape = Square(side: 3)
let boxed: Any = anyShape
if let sq = boxed as? Square { print("square side", sq.side) }
// from a generic value
func describe<T>(_ v: T) -> String {
    if let i = v as? Int { return "int \(i)" }
    if let s = v as? any Shape { return "shape \(s.area())" }
    return "something"
}
print(describe(5), describe(Square(side: 1)), describe("x"))
let x: Any = 42
let n = x as! Int
print(n * 2, x is String, x is Int)
let maybe: Any? = 7
if let m = maybe as? Int { print("maybe", m) }
// class references keep their dynamic class
func store(_ v: Any) -> Wrapper { Wrapper(payload: v, tag: "t") }
let w = store(Dog())
if let d = w.payload as? Dog { print("dog in wrapper", d.speak()) }
if let a = w.payload as? Animal { print("animal in wrapper", a.speak()) }
print(w.payload is Cat)
var bag: [Any] = []
bag.append(1)
bag.append("s")
bag.append(Cat())
let copy = bag
print(copy.count, bag.filter { $0 is Int }.count, bag.compactMap { $0 as? String })
func pick(_ x: Any) -> String {
    switch x {
    case is Dog: return "dog"
    case let a as Animal: return "animal " + a.speak()
    case let s as String where s.count > 3: return "long string"
    case let s as String: return "string \(s)"
    default: return "?"
    }
}
print(pick(Dog()), pick(Cat()), pick("hello"), pick("hi"), pick(3))
if case is Point = items[3] { print("if case is") }

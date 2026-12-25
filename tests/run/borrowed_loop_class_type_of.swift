protocol Animal { var name: String { get }; func sound() -> String }
extension Animal { func speak() -> String { "\(name) says \(sound())" } }
class Pet: Animal { let name: String; init(name: String) { self.name = name }; func sound() -> String { "..." } }
final class Dog: Pet { override func sound() -> String { "woof" } }
final class Cat: Pet { var lives = 9; override func sound() -> String { "meow" } }
let pets: [Pet] = [Dog(name: "Rex"), Cat(name: "Tom")]
print(pets.map { $0.speak() })
let animals: [any Animal] = pets
print(animals.count, animals.map(\.name))
for p in pets { if let c = p as? Cat { c.lives -= 1; print(c.name, c.lives) }; print(p is Dog, type(of: p)) }
let cats = pets.compactMap { $0 as? Cat }; print(cats.count)
func loudest<T: Animal>(_ xs: [T]) -> String { xs.map { $0.sound().uppercased() }.joined() }
print(loudest(pets), loudest([Dog(name: "a")]))
class Shape { func area() -> Double { 0 }; var desc: String { "\(Self.self) \(area())" } }
class Rect: Shape { let w, h: Double; init(w: Double, h: Double) { self.w = w; self.h = h }; override func area() -> Double { w * h } }
class Square: Rect { init(_ s: Double) { super.init(w: s, h: s) } }
let shapes: [Shape] = [Rect(w: 2, h: 3), Square(2)]
print(shapes.map(\.desc), shapes.map { $0.area() }.reduce(0, +))
print(shapes.sorted { $0.area() < $1.area() }.map { String(describing: type(of: $0)) })
struct PS { var s: String }
enum K { case a(String) }
func f(_ ps: [PS], _ ks: [K]) { for p in ps { print(type(of: p)) }; for k in ks { print(type(of: k), k) } }
f([PS(s: "x")], [.a("y")])
let ps = [PS(s: "z")]; for p in ps { print(type(of: p), ps.count) }

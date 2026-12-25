enum Mode: Hashable { case fast, slow; static let normal = Mode.slow }
let m: Mode = .normal
let a: [Mode] = [.fast, .normal]
let s: Set<Mode> = [.normal]
print(m, a, s)
enum Color { case rgb(Int, Int, Int), named(String)
  static var red: Color { .rgb(255, 0, 0) }
  static func gray(_ v: Int) -> Color { .rgb(v, v, v) } }
func show(_ c: Color) { switch c { case let .rgb(r, g, b): print(r, g, b); case .named(let n): print(n) } }
show(.red); show(.gray(7)); show(.named("x"))
let cs: [Color] = [.red, .gray(1)]
print(cs.count)

let limit = 10
struct P: Equatable { var x, y: Int }
let origin = P(x: 0, y: 0)
func classify(_ n: Int) -> String { switch n { case 0: "zero"; case limit: "limit"; case let k where k > limit: "big"; default: "small" } }
print([0, 3, 10, 11].map(classify))
func where_(_ p: P) -> String { switch p { case origin: "origin"; default: "elsewhere" } }
print(where_(origin), where_(P(x: 1, y: 1)))
func f(_ n: Int) -> String { let lim = 3; switch n { case lim: return "lim"; default: return "no" } }
print(f(3), f(2))

func maker(_ n: Int) -> (Int) -> Int { { $0 + n } }
func maker(_ s: String) -> (String) -> String { { $0 + s } }
let a = maker(2)
let b = maker("!")
print(a(1), b("x"), maker(10)(5))

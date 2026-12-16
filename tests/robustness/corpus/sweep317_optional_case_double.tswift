enum E { case a, b(Int) }
let xs: [E?] = [.a, nil, .b(2)]
let f = xs.first
switch f {
case .a: print("a")
case .b(let n): print(n)
case .some(.none): print("inner nil")
case .none: print("empty")
}

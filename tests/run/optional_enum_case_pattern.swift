// An enum case pattern matches an optional subject through Optional promotion (#312):
// `case .number(let n)` on a `Token?` is `case .number(let n)?`.
enum Token { case number(Int), minus, plus }
func f(_ t: Token?) -> Int {
    switch t {
    case .number(let n): return n
    case .minus: return -1
    case nil: return -100
    default: return 0
    }
}
print(f(.number(4)), f(.minus), f(.plus), f(nil))
let t: Token? = .minus
if case .minus = t { print("minus") }
let u: Token? = .number(7)
if case .number(let n) = u { print("got", n) }
if case Token.plus = u { print("plus?") } else { print("not plus") }
let none: Token? = nil
switch none {
case .minus: print("minus")
case .none: print("none")
default: print("other")
}
let tokens: [Token?] = [.plus, nil, .number(1)]
for case .number(let n) in tokens { print("number", n) }
let nested: Token?? = .some(.some(.minus))
if case .minus = nested { print("nested minus") }

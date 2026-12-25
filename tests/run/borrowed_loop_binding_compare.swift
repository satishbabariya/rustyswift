struct P: Equatable { var x: Int; var s: String }
func run(_ ps: [P]) { for p in ps { print(p == P(x: 1, s: "a")) } }
run([P(x: 1, s: "a")])
enum E: Equatable { case a(String), b }
func run2(_ es: [E]) { for e in es { print(e == .b, e == E.a("x")) } }
run2([.b, .a("x")])
func dups(_ ps: [P]) -> Int {
  var n = 0
  for a in ps { for b in ps where a == b { n += 1 }; if ps.filter({ $0 == a }).count > 1 { print("dup", a.s) } }
  return n
}
print(dups([P(x: 1, s: "a"), P(x: 1, s: "a"), P(x: 2, s: "b")]))
func names(_ xs: [String]) { for s in xs { print(s == "b", s != "a", s < "b") } }
names(["a", "b"])
func opt(_ xs: [P?]) { for o in xs { print(o == nil, o == P(x: 1, s: "a")) } }
opt([nil, P(x: 1, s: "a")])
func tup(_ xs: [(Int, String)]) { for (i, s) in xs { print(i == 1, s == "z") } }
tup([(1, "z"), (2, "y")])
enum Cmd { case push(Int), pop, add, mul }
extension Cmd: Equatable {}
func exec(_ prog: [Cmd]) -> Int? { var st: [Int] = []
  for c in prog { switch c { case .push(let v): st.append(v)
    case .pop: _ = st.popLast()
    case .add, .mul: guard st.count >= 2 else { return nil }; let b = st.removeLast(), a = st.removeLast(); st.append(c == .add ? a + b : a * b) } }
  return st.last }
print(exec([.push(2), .push(3), .add, .push(4), .mul]) ?? -1, exec([.add]) as Any)

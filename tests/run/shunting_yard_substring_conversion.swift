enum Token: Equatable { case num(Double), op(Character), lp, rp }
func lex(_ s: String) -> [Token] {
  var out: [Token] = []; var i = s.startIndex
  while i < s.endIndex {
    let c = s[i]
    if c.isNumber || c == "." { var j = i; while j < s.endIndex && (s[j].isNumber || s[j] == ".") { j = s.index(after: j) }; out.append(.num(Double(s[i..<j])!)); i = j; continue }
    switch c { case "(": out.append(.lp); case ")": out.append(.rp); case "+", "-", "*", "/": out.append(.op(c)); default: break }
    i = s.index(after: i)
  }
  return out
}
func prec(_ c: Character) -> Int { c == "+" || c == "-" ? 1 : 2 }
func rpn(_ ts: [Token]) -> [Token] {
  var out: [Token] = [], st: [Token] = []
  for t in ts {
    switch t {
    case .num: out.append(t)
    case .op(let o):
      while case .op(let p)? = st.last, prec(p) >= prec(o) { out.append(st.removeLast()) }
      st.append(t)
    case .lp: st.append(t)
    case .rp: while let top = st.last, top != .lp { out.append(st.removeLast()) }; st.removeLast()
    }
  }
  return out + st.reversed()
}
func eval(_ ts: [Token]) -> Double {
  var st: [Double] = []
  for t in ts { if case .num(let v) = t { st.append(v) } else if case .op(let o) = t { let b = st.removeLast(), a = st.removeLast(); st.append(o == "+" ? a + b : o == "-" ? a - b : o == "*" ? a * b : a / b) } }
  return st[0]
}
for e in ["1 + 2 * 3", "(1 + 2) * 3", "10 / 4 - 0.5", "2 * (3 + 4) * 5"] { print(e, "=", eval(rpn(lex(e)))) }

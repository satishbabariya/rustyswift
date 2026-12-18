protocol P { var x: Int { get set } }
struct S: P { var x: Int = 0 { didSet { print("didSet", oldValue, "->", x) } } }
func setIt<T: P>(_ v: inout T) { v.x = 5 }
var s = S()
setIt(&s)
s.x = 7
print(s.x)

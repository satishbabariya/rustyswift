// computed_props.swift with every line that has a syntax error removed, so the rest reaches the lowering
struct S {
    var n: Int
    var double: Int { n * 2 }
    var bad: Int { get { "s" } }
    static var shared: Int { 1 }
}
var s = S(n: 1)
s.double = 5
s.settable = 3
print(s.double, s.settable, S.shared)

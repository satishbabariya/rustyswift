struct S {
    var n: Int
    var double: Int { n * 2 }
    var settable: Int { get { n } set { n = newValue } }
    var bad: Int { get { "s" } }
    static var shared: Int { 1 }
    var willy: Int = 0 { willSet { print(newValue) } didSet { print(oldValue) } }
}
var s = S(n: 1)
s.double = 5
s.settable = 3
print(s.double, s.settable, S.shared)

// Computed properties named like the std traits' methods (`hash`, `clone`, `eq`, `to_string`).
struct S {
    var n = 2
    var hash: Int { n * 7 }
    var clone: S { S(n: n + 1) }
    var to_string: String { "s" }
}
class K {
    var n = 1
    var clone: Int { n + 40 }
    var eq: Bool { true }
}
class K2: K {
    override var clone: Int { 99 }
}
let s = S()
let t = s
print(s.hash, s.clone.n, t.n, s.to_string)
let ks: [K] = [K(), K2()]
print(ks.map { $0.clone }, ks[0].eq)
protocol Hashy { var hash: Int { get } }
struct Sq: Hashy {
    var n = 2
    var hash: Int { n * 7 }
    func twice() -> Int { hash + self.hash }
    static var eq: Int { 5 }
    static func clone() -> Sq { Sq(n: eq) }
}
final class Cc: Hashy {
    var hash: Int { 3 }
    func show() -> String { "\(hash)" }
}
func h<T: Hashy>(_ t: T) -> Int { t.hash }
let xs: [any Hashy] = [Sq(), Cc()]
print(Sq().twice(), Sq.eq, Sq.clone().n, h(Sq()), h(Cc()), xs.map { $0.hash }, Cc().show())
let kp = \Sq.hash
print(Sq()[keyPath: kp])

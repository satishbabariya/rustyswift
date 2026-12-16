struct Outer {
    struct Inner {
        func f(_ x: Int) -> String { "i" }
        func f(_ x: Double) -> String { "d" }
    }
    enum Kind { case a, b }
    func g(_ k: Kind) -> String { "\(k)" }
    func g(_ k: Kind?) -> String { "opt" }
}
print(Outer.Inner().f(1), Outer.Inner().f(1.5), Outer().g(.a))

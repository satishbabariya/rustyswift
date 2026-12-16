struct S {
    var x: Int
    init() {}
    init(a: Int) { self.x = a; self.y = 1 }
    init(a: Int) { x = a }
    init?(fail: Bool) { return nil }
}
let s = S(a: 1)
let t = S(fail: true)
let u = S.init(a: 1)
let v = S(x: 1)

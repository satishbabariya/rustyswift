actor A {
    var n = 0
    func set(_ x: Int) { n = x }
    func set(_ x: String) { n = x.count }
}
let a = A()
a.set(1)

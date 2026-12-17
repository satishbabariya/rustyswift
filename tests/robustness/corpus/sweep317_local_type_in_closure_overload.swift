func f(_ x: Int) -> Int { x }
func f(_ x: String) -> Int { x.count }
let r = [1, 2].map { n -> Int in
    struct Acc { var t = 0 }
    var a = Acc()
    a.t = f(n) + f("ab")
    return a.t
}
print(r)

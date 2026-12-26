// more optional-chain writebacks
protocol Toggle: AnyObject { var on: Bool { get set } }
final class L: Toggle { var on = false }
struct S { var on = false; var n = 0 }
final class Holder {
    var byName: [String: any Toggle] = ["a": L()]
    var structs: [String: S] = ["x": S()]
    var opt: S? = S()
    func go() {
        byName["a"]?.on.toggle()
        byName["zz"]?.on.toggle()
        structs["x"]?.on.toggle()
        structs["x"]?.n += 5
        opt?.n += 2
        opt?.on = true
    }
}
let h = Holder(); h.go(); h.go()
print(h.byName["a"]!.on, h.structs["x"]!, h.opt!)

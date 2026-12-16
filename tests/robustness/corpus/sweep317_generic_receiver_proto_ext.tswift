protocol Named { var name: String { get } }
extension Named {
    func tag(_ n: Int) -> String { "\(name)#\(n)" }
    func tag(_ s: String) -> String { "\(name)@\(s)" }
}
struct Cat: Named { var name: String }
func both<T: Named>(_ x: T) -> String { x.tag(1) + " " + x.tag("home") }
print(both(Cat(name: "tom")))

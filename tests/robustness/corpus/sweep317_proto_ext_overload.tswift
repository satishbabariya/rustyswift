protocol Named { var name: String { get } }
extension Named {
    func greet(_ n: Int) -> String { "\(name) x\(n)" }
    func greet(_ s: String) -> String { "\(name) to \(s)" }
}
struct Dog: Named { var name = "rex" }
print(Dog().greet(2), Dog().greet("bob"))

// `Optional.map` on `self`, a stored property and a variable used again
protocol Render { func render() -> String }
extension Int: Render { func render() -> String { "i\(self)" } }
extension Optional: Render where Wrapped: Render {
    func render() -> String { map { $0.render() } ?? "null" }
    func renderSelf() -> String { self.map { $0.render() } ?? "nil" }
}

struct Holder {
    var text: String?
    var list: [Int]?
    func size() -> Int { text.map { $0.count } ?? 0 }
    func items() -> Int { self.list.map { $0.count } ?? 0 }
}

final class Box {
    var text: String? = "abc"
    func size() -> Int { text.map { $0.count } ?? 0 }
}

func twice(_ x: String?) -> Int {
    let n = x.map { $0.count } ?? 0
    return n + (x?.count ?? 0)
}

let a: Int? = 3, b: Int? = nil
print(a.render(), b.render(), a.renderSelf(), b.renderSelf())
print(Holder(text: "hello", list: [1, 2]).size(), Holder(text: nil, list: [1]).items(), Box().size(), twice("ab"), twice(nil))

// in a loop the variable is used again; at its last use it is moved
func loop(_ x: String?) -> Int {
    var r = 0
    for _ in 0..<3 { r += x.map { $0.count } ?? 0 }
    return r
}
func last(_ x: String?) -> Int { x.map { $0.count } ?? 0 }
print(loop("ab"), last("abc"))

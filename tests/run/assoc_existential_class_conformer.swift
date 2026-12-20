// A class conforming to a protocol with an associated type and a generic requirement, in an 'any P'.
protocol Renderer {
    associatedtype Out
    func render() -> Out
    func stamp<T: CustomStringConvertible>(_ t: T) -> String
}
final class Doc: Renderer {
    let title: String
    init(title: String) { self.title = title }
    func stamp<T: CustomStringConvertible>(_ t: T) -> String { "#" + t.description }
    func render() -> String { "<" + title + ">" }
}
struct Page: Renderer {
    func stamp<T: CustomStringConvertible>(_ t: T) -> String { "p" + t.description }
    func render() -> Int { 7 }
}
let rs: [any Renderer] = [Doc(title: "a"), Page()]
for r in rs { print(r.stamp(1), r.render()) }
print(Doc(title: "b").stamp("x"))

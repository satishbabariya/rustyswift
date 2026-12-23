// An `open` class (with no subclass in its module) whose generic and plain methods meet a
// protocol's requirements: called directly, through the protocol and through a generic
public protocol Renderer {
    func render() -> String
    func stamp<T: CustomStringConvertible>(_ t: T) -> String
}
open class Doc: Renderer {
    public let title: String
    public init(title: String) { self.title = title }
    open func stamp<T: CustomStringConvertible>(_ t: T) -> String { title + "#" + t.description }
    open func render() -> String { "<" + title + ">" }
}
func both<R: Renderer>(_ r: R) -> String { r.render() + " " + r.stamp(2) }
let d = Doc(title: "a")
print(d.stamp(1), d.render())
print(both(d))
let r: any Renderer = Doc(title: "b")
print(r.render())

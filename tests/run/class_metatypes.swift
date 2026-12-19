// Metatype values of a class hierarchy with overridable type members: a `var` of type `Base.Type`
// reassigned, returned from a function (a ternary joins two metatypes), stored in a Dictionary and
// an Optional, constructed from (`required init`), printed with `debugPrint`.
// Expected output from Swift 6 (module name aside).
class Widget {
    class var kind: String { "widget" }
    class func build(_ n: Int) -> [String] { (0..<n).map { "\(kind)\($0)" } }
    required init() {}
}
class Button: Widget {
    override class var kind: String { "button" }
}
class Toggle: Button {
    override class var kind: String { "toggle" }
    override class func build(_ n: Int) -> [String] { super.build(n).map { $0.uppercased() } }
}
func pick(_ on: Bool) -> Widget.Type { on ? Toggle.self : Button.self }
var t: Widget.Type = Widget.self
print(t.kind)
t = Button.self
print(t.kind, t.build(2))
t = pick(true)
print(t.kind, t.build(3))
let registry: [String: Widget.Type] = ["b": Button.self, "t": Toggle.self, "w": Widget.self]
for key in registry.keys.sorted() {
    let w = registry[key]!.init()
    print(key, registry[key]!, type(of: w).kind)
}
debugPrint(t)
let m: Widget.Type? = registry["t"]
if let m = m { print("found", m.kind) }
func makeAll(_ types: [Widget.Type]) -> [Widget] { types.map { (w: Widget.Type) in w.init() } }
print(makeAll([Widget.self, Toggle.self]).map { type(of: $0).kind })

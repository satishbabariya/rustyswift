struct Point { var x: Int; var y: Int; var name: String { "P(\(x),\(y))" } }
@dynamicMemberLookup
struct Box<T> {
    var value: T
    var tag = "box"
    subscript<U>(dynamicMember kp: WritableKeyPath<T, U>) -> U {
        get { value[keyPath: kp] }
        set { value[keyPath: kp] = newValue }
    }
}
@dynamicMemberLookup
final class Settings {
    private var store: [String: Int] = [:]
    subscript(dynamicMember key: String) -> Int {
        get { store[key] ?? 0 }
        set { store[key] = newValue }
    }
    var keys: [String] { store.keys.sorted() }
}
var b = Box(value: Point(x: 1, y: 2))
b.y = 20
b.x *= 3
print(b.x, b.y, b.tag, "\(b.x)-\(b.y)")
let s = Settings()
s.volume = 7
s.volume += 1
s.brightness = 3
print(s.volume, s.brightness, s.missing, s.keys)
let boxes = [Box(value: Point(x: 3, y: 0)), Box(value: Point(x: 1, y: 5))]
print(boxes.map { $0.x + $0.y }, boxes.sorted { $0.x < $1.x }.map(\.value.x))
func show(_ s: Settings) -> String { "v=\(s.volume)" }
print(show(s))
let ob: Box<Point>? = b
print(ob?.x as Any)
@dynamicMemberLookup
struct Config {
    var values: [String: String]
    subscript(dynamicMember key: String) -> String { values[key] ?? "?" }
}
let cfg = Config(values: ["host": "localhost", "port": "8080"])
print(cfg.host, cfg.port, cfg.user, cfg.values.count)

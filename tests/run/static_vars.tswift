// `static var` (#241): a lazy global variable that belongs to a type; `count`, `Self.count` and
// `Config.count` all name it, and accesses are checked like those of top-level variables.

struct Config {
    static var count = 0
    static var names: [String] = []
    static let limit = 3
    static func bump() { count += 1; names.append("n\(count)") }
    func show() -> String { "\(Config.count) \(Self.names)" }
}
final class Registry {
    static var shared = Registry()
    var items: [Int] = []
    deinit { print("registry gone") }
}
enum Level {
    case low
    static var current = Level.low
}
extension Config { static var extra = 10 }
Config.bump()
Config.count += 5
Config.names.append("x")
Registry.shared.items.append(1)
print(Config.count, Config.names, Config().show(), Config.extra, Config.limit, Registry.shared.items.count, Level.current)
Registry.shared = Registry()
Config.extra = Config.extra * 2
print(Config.extra)

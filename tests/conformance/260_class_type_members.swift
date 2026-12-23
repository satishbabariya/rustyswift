// Class type members (#553): extension members with a dynamic `Self`, metatypes in closures,
// failable, throwing and async `required` initializers through a metatype, and overridden
// `async` class methods.

enum PluginError: Error, CustomStringConvertible {
    case rejected(String)
    var description: String {
        switch self {
        case .rejected(let why): return "rejected: \(why)"
        }
    }
}

class Plugin {
    let config: String
    required init() { config = "default" }
    required init?(config: String) {
        if config.isEmpty { return nil }
        self.config = config
    }
    required init(validated: String) throws {
        if validated.count > 8 { throw PluginError.rejected(validated) }
        config = validated
    }
    required init(remote: String) async {
        config = "remote:" + remote
    }
    class var id: String { "plugin" }
    class func priority() -> Int { 0 }
    class func warmUp() async -> String { "warm \(id)" }
    func run() -> String { "\(Self.id)[\(config)]" }
}

extension Plugin {
    class func banner() -> String { "== \(id) (\(priority())) ==" }
    static func spawn(_ n: Int) -> [Plugin] { (0..<n).map { _ in Self() } }
}

class Logger: Plugin {
    override class var id: String { "logger" }
    override class func priority() -> Int { 5 }
    override class func warmUp() async -> String { "log " + (await super.warmUp()) }
}

final class AuditLogger: Logger {
    required init() { super.init() }
    required init?(config: String) {
        if config == "off" { return nil }
        super.init(config: config.uppercased())
    }
    required init(validated: String) throws {
        try super.init(validated: validated + "!")
    }
    required init(remote: String) async {
        await super.init(remote: remote + "/audit")
    }
    override class var id: String { "audit" }
    override class func warmUp() async -> String { "audit then " + (await super.warmUp()) }
}

extension Logger {
    class func level() -> String { "\(id) at \(priority())" }
}

let kinds: [Plugin.Type] = [Plugin.self, Logger.self, AuditLogger.self]
print(kinds.map { $0.banner() })
print(kinds.map { $0.init() }.map { $0.run() })
print(kinds.sorted { $0.priority() > $1.priority() }.map { $0.id })
print(kinds.compactMap { $0.init(config: "off") }.map { $0.run() })
print(AuditLogger.spawn(2).map { $0.run() }, Logger.level(), AuditLogger.level())

for k in kinds {
    print(k.init(config: "x")?.run() ?? "nil", k.init(config: "")?.run() ?? "nil")
    do {
        print(try k.init(validated: "short").run())
        print(try k.init(validated: "far too long").run())
    } catch {
        print("error:", error)
    }
    let p = await k.init(remote: "host")
    print(p.run(), await k.warmUp())
}

let registry: [String: Plugin.Type] = ["log": Logger.self, "audit": AuditLogger.self]
for key in registry.keys.sorted() {
    let t = registry[key]!
    print(key, t.id, type(of: t.init()) == t, await t.warmUp())
}

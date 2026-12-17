func defaults() -> [String: Int] { ["retries": 3] }

struct Origin {
    let name: String
}

func origin() -> Origin { Origin(name: "built-in") }

public struct Settings {
    public static var table = defaults()
    public static let limit = defaults().count * 10
    static var source = origin()

    public static func sourceName() -> String { source.name }
}

extension Settings {
    public static var history = [defaults().count]
}

public enum Mode {
    case fast, slow
    public static var current = initialMode()
}

func initialMode() -> Mode { .slow }

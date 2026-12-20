/// Knows plugin types by id and keeps instances, ordered by priority.
struct Registry {
    private var types: [String: any Plugin.Type] = [:]
    private(set) var active: [any Plugin] = []

    mutating func register(_ type: any Plugin.Type) {
        types[type.id] = type
    }

    var known: [String] { types.keys.sorted() }

    @discardableResult
    mutating func activate(_ id: String) -> Bool {
        guard let t = types[id] else { return false }
        active.append(t.make())
        active.sort { $0.priority > $1.priority }
        return true
    }

    mutating func add(_ p: any Plugin) {
        active.append(p)
        active.sort { $0.priority > $1.priority }
    }

    func run(_ input: String) -> String {
        for p in active {
            if let out = p.handle(input) { return "\(type(of: p).id): \(out)" }
        }
        return "unhandled: \(input)"
    }

    func plugins<P: Plugin>(of type: P.Type) -> [P] {
        active.compactMap { $0 as? P }
    }
}

/// Combines two plugins of the same type through the `Self` requirement.
func combine<P: Plugin>(_ a: P, _ b: P) -> P { a.merged(with: b) }

func makeAll(_ types: [any Plugin.Type]) -> [any Plugin] { types.map { $0.make() } }

func describeAll(_ ps: [any Plugin]) -> [String] { ps.map { $0.describe() } }

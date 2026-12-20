/// A model type writes its fields by hand; `Fields` collects them.
struct Fields {
    private(set) var pairs: [(String, Node)] = []
    mutating func add<T: Serializable>(_ key: String, _ value: T) {
        pairs.append((key, value.serialized()))
    }
    var node: Node { .object(pairs) }
}

/// Reads fields back, by type.
struct Reader {
    let node: Node
    func get<T: Deserializable>(_ key: String, as type: T.Type = T.self) -> T? {
        node[key].flatMap { T(from: $0) }
    }
    func list<T: Deserializable>(_ key: String) -> [T]? {
        guard case let .array(xs)? = node[key] else { return nil }
        let items = xs.compactMap { T(from: $0) }
        return items.count == xs.count ? items : nil
    }
}

protocol Model: Codec {
    static var kind: String { get }
    func write(into f: inout Fields)
    init?(reader: Reader)
}

extension Model {
    func serialized() -> Node {
        var f = Fields()
        f.add("kind", Self.kind)
        write(into: &f)
        return f.node
    }
    init?(from value: Node) {
        guard value["kind"] == .string(Self.kind) else { return nil }
        self.init(reader: Reader(node: value))
    }
}

struct Point: Model, Equatable {
    static let kind = "point"
    var x: Int, y: Int
    init(x: Int, y: Int) { self.x = x; self.y = y }
    func write(into f: inout Fields) {
        f.add("x", x)
        f.add("y", y)
    }
    init?(reader r: Reader) {
        guard let x: Int = r.get("x"), let y = r.get("y", as: Int.self) else { return nil }
        self.init(x: x, y: y)
    }
}

struct Track: Model {
    static let kind = "track"
    var title: String
    var points: [Point]
    var rating: Double?
    var tags: [String: Int]
    func write(into f: inout Fields) {
        f.add("title", title)
        f.add("points", points)
        f.add("rating", rating)
        f.add("tags", tags)
    }
    init(title: String, points: [Point], rating: Double?, tags: [String: Int]) {
        self.title = title
        self.points = points
        self.rating = rating
        self.tags = tags
    }
    init?(reader r: Reader) {
        guard let title: String = r.get("title"), let points: [Point] = r.list("points") else { return nil }
        self.init(title: title, points: points, rating: r.get("rating"), tags: [:])
    }
}

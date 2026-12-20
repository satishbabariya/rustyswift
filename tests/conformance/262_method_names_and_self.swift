// Methods free to take any name (`clone`, `hash`, `eq`, `into`, `fmt`), with value semantics
// intact, and `Self` in generic classes (`Self(…)`, `-> Self`, `type(of: x).init(…)`).

struct Version {
    var major: Int
    var minor: Int
    func clone() -> Version { Version(major: major, minor: minor + 1) }
    func hash() -> Int { major * 1000 + minor }
    func eq(_ other: Version) -> Bool { hash() == other.hash() }
    func fmt() -> String { "v\(major).\(minor)" }
    func into() -> [Int] { [major, minor] }
}

enum Level {
    case low, high
    func cmp(_ o: Level) -> Int { self == o ? 0 : (self == .low ? -1 : 1) }
    var hash: Int { self == .low ? 1 : 2 }
}

protocol Snapshot {
    func hash() -> Int
    func fmt() -> String
}

final class Registry<Key: Hashable, Value> {
    var items: [Key: Value]
    required init(_ items: [Key: Value]) { self.items = items }
    func with(_ k: Key, _ v: Value) -> Self {
        var copy = items
        copy[k] = v
        return Self(copy)
    }
    func emptied() -> Self { type(of: self).init([:]) }
    var count: Int { items.count }
}

extension Version: Snapshot {}

var v = Version(major: 1, minor: 2)
let saved = v
v.minor = 9
let next: Version = saved.clone()
print(saved.fmt(), v.fmt(), next.fmt(), saved.eq(Version(major: 1, minor: 2)), saved.into(), saved.hash())
let snap: any Snapshot = v
print(snap.fmt(), snap.hash())
print(Level.low.cmp(.high), Level.high.cmp(.high), Level.high.hash)

let r = Registry(["a": 1])
let r2 = r.with("b", 2).with("c", 3)
print(r.count, r2.count, r2.items["c"] ?? 0, r2.emptied().count)
let versions = [v, saved, next].map { $0.clone() }
print(versions.map { $0.fmt() })

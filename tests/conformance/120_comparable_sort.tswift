// Comparable conformance on structs and enums: sort(), sorted(), min/max, ranges of a custom
// Comparable type, binary search via comparison, and synthesized Comparable for simple enums.
struct Version: Comparable, CustomStringConvertible {
    let major: Int
    let minor: Int
    let patch: Int

    init(_ s: String) {
        let parts = s.split(separator: ".").map { Int($0) ?? 0 }
        major = parts.count > 0 ? parts[0] : 0
        minor = parts.count > 1 ? parts[1] : 0
        patch = parts.count > 2 ? parts[2] : 0
    }

    static func < (a: Version, b: Version) -> Bool {
        (a.major, a.minor, a.patch) < (b.major, b.minor, b.patch)
    }

    var description: String { "\(major).\(minor).\(patch)" }
}

enum Priority: Comparable {
    case low, medium, high, critical
}

struct Ticket: Comparable {
    let priority: Priority
    let id: Int

    static func < (a: Ticket, b: Ticket) -> Bool {
        if a.priority != b.priority {
            return a.priority > b.priority
        }
        return a.id < b.id
    }
}

var versions = ["1.10.0", "1.2", "1.2.10", "0.9.9", "2", "1.2.9"].map { Version($0) }
versions.sort()
print(versions)
print(versions.min()!, versions.max()!, Version("1.2") == Version("1.2.0"))
let supported = Version("1.2.5")...Version("1.10.0")
print(versions.filter { supported.contains($0) })
print(Version("3.0") > Version("2.99.99"), Version("1.0.1") <= Version("1.0.1"))
print(Priority.low < .high, [Priority.high, .low, .critical, .medium].sorted(), Priority.critical > .high)
let tickets = [
    Ticket(priority: .low, id: 4), Ticket(priority: .critical, id: 9), Ticket(priority: .high, id: 2),
    Ticket(priority: .critical, id: 1), Ticket(priority: .low, id: 1),
]
print(tickets.sorted().map { "\($0.priority)#\($0.id)" })
print(tickets.min()!.id, tickets.max()!.priority)

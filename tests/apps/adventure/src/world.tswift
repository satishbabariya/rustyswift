enum Direction: String, CaseIterable {
    case north, south, east, west, up, down

    var opposite: Direction {
        switch self {
        case .north: return .south
        case .south: return .north
        case .east: return .west
        case .west: return .east
        case .up: return .down
        case .down: return .up
        }
    }

    static func parse(_ word: borrowing String) -> Direction? {
        switch word {
        case "n", "north": return .north
        case "s", "south": return .south
        case "e", "east": return .east
        case "w", "west": return .west
        case "u", "up": return .up
        case "d", "down": return .down
        default: return nil
        }
    }
}

struct Item: Equatable {
    let id: String
    let name: String
    let weight: Int
    var points: Int = 0
    var lightSource = false
}

/// A way out of a room, possibly locked by an item.
struct Exit {
    let to: String
    var lockedBy: String? = nil
}

final class Room {
    let id: String
    let title: String
    let text: String
    var dark = false
    var items: [Item] = []
    var exits: [Direction: Exit] = [:]
    var visits = 0

    init(id: String, title: String, text: String) {
        self.id = id
        self.title = title
        self.text = text
    }

    func take(_ name: borrowing String) -> Item? {
        guard let i = items.firstIndex(where: { $0.name == name || $0.id == name }) else { return nil }
        return items.remove(at: i)
    }

    func exitList() -> String {
        let names = Direction.allCases.filter { exits[$0] != nil }.map { $0.rawValue }
        return names.isEmpty ? "none" : names.joined(separator: ", ")
    }
}

/// The map: rooms by id, connected both ways.
struct World {
    private(set) var rooms: [String: Room] = [:]
    let start: String

    init(start: String) {
        self.start = start
    }

    mutating func add(_ room: Room) {
        rooms[room.id] = room
    }

    func connect(_ a: String, _ dir: Direction, _ b: String, lockedBy key: String? = nil) {
        rooms[a]!.exits[dir] = Exit(to: copy b, lockedBy: copy key)
        rooms[b]!.exits[dir.opposite] = Exit(to: a, lockedBy: key)
    }

    func room(_ id: borrowing String) -> Room {
        guard let r = rooms[id] else { fatalError("no room \(id)") }
        return r
    }

    var totalPoints: Int {
        rooms.values.map { r in r.items.reduce(0) { $0 + $1.points } }.reduce(0, +)
    }
}

func buildWorld() -> World {
    var w = World(start: "gate")
    let gate = Room(id: "gate", title: "Iron Gate", text: "A rusted gate stands open to the north.")
    gate.items.append(Item(id: "lamp", name: "brass lamp", weight: 3, lightSource: true))
    w.add(gate)
    let yard = Room(id: "yard", title: "Courtyard", text: "Weeds push through cracked flagstones.")
    yard.items.append(Item(id: "key", name: "small key", weight: 1))
    yard.items.append(Item(id: "rock", name: "heavy rock", weight: 12))
    w.add(yard)
    let hall = Room(id: "hall", title: "Great Hall", text: "Banners hang in tatters from the beams.")
    hall.items.append(Item(id: "cup", name: "silver cup", weight: 2, points: 10))
    w.add(hall)
    let cellar = Room(id: "cellar", title: "Cellar", text: "Barrels line the damp walls.")
    cellar.dark = true
    cellar.items.append(Item(id: "coin", name: "gold coin", weight: 1, points: 25))
    w.add(cellar)
    let tower = Room(id: "tower", title: "Tower Top", text: "Wind howls around the parapet.")
    tower.items.append(Item(id: "crown", name: "jeweled crown", weight: 4, points: 50))
    w.add(tower)
    w.connect("gate", .north, "yard")
    w.connect("yard", .north, "hall")
    w.connect("hall", .down, "cellar")
    w.connect("hall", .up, "tower", lockedBy: "key")
    return w
}

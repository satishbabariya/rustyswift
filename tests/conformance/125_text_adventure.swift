// A text adventure as a state machine: rooms as a raw-value enum, exits and items in
// dictionaries, parsed commands with associated values, a locked door and a scoring rule.
// Ownership: dictionary keys used again are passed as `copy` (valid Swift 5.9+ on locals).
enum Room: String, CaseIterable {
    case hall, library, cellar, vault, garden
}

enum Command {
    case go(String)
    case take(String)
    case drop(String)
    case use(String)
    case look
    case inventory
    case unknown(String)

    init(_ text: String) {
        let words = text.lowercased().split(separator: " ").map { String($0) }
        guard let verb = words.first else {
            self = .unknown("")
            return
        }
        let rest = words.dropFirst().joined(separator: " ")
        switch verb {
        case "go", "walk": self = .go(rest)
        case "take", "get": self = .take(rest)
        case "drop": self = .drop(rest)
        case "use": self = .use(rest)
        case "look", "l": self = .look
        case "inventory", "i": self = .inventory
        default: self = .unknown(verb)
        }
    }
}

struct Game {
    var location = Room.hall
    var exits: [Room: [String: Room]] = [
        .hall: ["north": .library, "down": .cellar, "east": .garden],
        .library: ["south": .hall],
        .cellar: ["up": .hall],
        .garden: ["west": .hall],
    ]
    var items: [Room: [String]] = [.library: ["lamp", "book"], .garden: ["key"], .vault: ["gold"]]
    var carrying: [String] = []
    var vaultOpen = false
    var moves = 0
    var score = 0

    func describe() -> String {
        let here = items[location] ?? []
        let doors = (exits[location] ?? [:]).keys.sorted().joined(separator: ", ")
        let things = here.isEmpty ? "nothing" : here.joined(separator: ", ")
        return "[\(location.rawValue)] exits: \(doors); you see: \(things)"
    }

    mutating func perform(_ cmd: Command) -> String {
        moves += 1
        switch cmd {
        case .go(let dir):
            guard let next = exits[location]?[copy dir] else {
                return "You can't go \(dir)."
            }
            if next == .cellar && !carrying.contains("lamp") {
                return "It is too dark to go down without a lamp."
            }
            location = next
            if next == .vault && !items[.vault, default: []].isEmpty {
                score += 10
            }
            return describe()
        case .take(let thing):
            guard let idx = items[location]?.firstIndex(of: thing) else {
                return "There is no \(thing) here."
            }
            items[location]!.remove(at: idx)
            carrying.append(copy thing)
            score += thing == "gold" ? 50 : 1
            return "Taken: \(thing)."
        case .drop(let thing):
            guard let idx = carrying.firstIndex(of: thing) else {
                return "You don't have \(thing)."
            }
            carrying.remove(at: idx)
            items[location, default: []].append(copy thing)
            return "Dropped \(thing)."
        case .use(let thing):
            if thing == "key" && location == .cellar && carrying.contains("key") {
                vaultOpen = true
                exits[.cellar]!["east"] = .vault
                exits[.vault] = ["west": .cellar]
                return "The vault door swings open."
            }
            return "Nothing happens."
        case .look:
            return describe()
        case .inventory:
            return carrying.isEmpty ? "You carry nothing." : "You carry: " + carrying.sorted().joined(separator: ", ")
        case .unknown(let w):
            moves -= 1
            return "I don't understand '\(w)'."
        }
    }
}

var game = Game()
let script = [
    "look", "go down", "go north", "take lamp", "take sword", "go south", "go down", "use key",
    "go up", "go east", "get key", "i", "go west", "go down", "use key", "go east", "take gold",
    "drop book", "dance", "inventory", "go west", "look",
]
for line in script {
    print("> \(line)")
    print(game.perform(Command(line)))
}
print("moves: \(game.moves), score: \(game.score), vault open: \(game.vaultOpen)")
print(Room.allCases.map { $0.rawValue }.filter { game.items[Room(rawValue: $0)!, default: []].isEmpty })

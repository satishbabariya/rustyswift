enum Command: Equatable {
    case go(Direction)
    case look
    case take(String)
    case drop(String)
    case inventory
    case score
    case save
    case restore
    case help
    case quit
    case unknown(String)
}

/// Turns a line into a command: verbs, abbreviations and "pick up" style phrases.
func parseCommand(_ line: String) -> Command {
    let words = line.lowercased().split(separator: " ").map { String($0) }.filter { !["the", "a", "an"].contains($0) }
    guard let verb = words.first else { return .unknown("") }
    let rest = words.dropFirst().joined(separator: " ")
    if let d = Direction.parse(verb) { return .go(d) }
    switch verb {
    case "go", "walk":
        if let d = Direction.parse(rest) { return .go(d) }
        return .unknown(copy line)
    case "look", "l": return .look
    case "take", "get", "grab": return rest.isEmpty ? .unknown(copy line) : .take(rest)
    case "pick":
        let object = words.dropFirst().filter { $0 != "up" }.joined(separator: " ")
        return object.isEmpty ? .unknown(copy line) : .take(object)
    case "drop", "put": return rest.isEmpty ? .unknown(copy line) : .drop(rest)
    case "inventory", "inv", "i": return .inventory
    case "score": return .score
    case "save": return .save
    case "restore", "load": return .restore
    case "help", "?": return .help
    case "quit", "q": return .quit
    default: return .unknown(copy line)
    }
}

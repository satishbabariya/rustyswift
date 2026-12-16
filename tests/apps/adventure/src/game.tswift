enum Outcome: Equatable {
    case playing
    case won
    case quit
}

final class Game {
    var world: World
    let player: Player
    var log: [String] = []
    var saved: Snapshot? = nil
    var outcome = Outcome.playing
    private var turnLimit: Int

    init(world: World, turnLimit: Int) {
        player = Player(at: copy world.start, capacity: 10)
        self.world = world
        self.turnLimit = turnLimit
    }

    func say(_ text: String) {
        log.append(text)
        print("  " + text)
    }

    func describe() {
        let room = world.room(player.location)
        if room.dark && !player.hasLight {
            say("It is pitch dark. You might be eaten by something.")
            return
        }
        room.visits += 1
        say("[\(room.title)] " + (room.visits == 1 ? copy room.text : "(again)"))
        if !room.items.isEmpty {
            say("You see: " + room.items.map { $0.name }.joined(separator: ", "))
        }
        say("Exits: " + room.exitList())
    }

    func move(_ dir: Direction) {
        let room = world.room(player.location)
        guard let exit = room.exits[dir] else {
            say("You can't go \(dir.rawValue).")
            return
        }
        if let key = exit.lockedBy, !player.has(key) {
            say("The way \(dir.rawValue) is locked.")
            return
        }
        player.location = copy exit.to
        describe()
    }

    func take(_ name: String) {
        let room = world.room(player.location)
        if room.dark && !player.hasLight {
            say("You fumble in the dark.")
            return
        }
        guard let item = room.take(name) else {
            say("There is no \(name) here.")
            return
        }
        let label = copy item.name
        if player.pick(copy item) {
            say("Taken: \(label).")
        } else {
            room.items.append(item)
            say("The \(label) is too heavy to carry with everything else.")
        }
    }

    func drop(_ name: String) {
        guard let item = player.drop(name) else {
            say("You don't have \(name).")
            return
        }
        say("Dropped: \(item.name).")
        world.room(player.location).items.append(item)
    }

    func save() {
        saved = Snapshot(location: copy player.location, inventory: copy player.inventory, score: player.score, moves: player.moves)
        say("Saved at move \(player.moves).")
    }

    func restore() {
        guard let s = saved else {
            say("Nothing saved.")
            return
        }
        // items picked up since the save go back to the room they came from: for this small
        // game, the room the player stands in
        let carried = copy player.inventory
        for item in carried where !s.inventory.contains(item) {
            _ = player.drop(copy item.id)
            world.room(player.location).items.append(item)
        }
        player.location = copy s.location
        player.moves = s.moves
        say("Restored to move \(s.moves) in \(world.room(s.location).title).")
    }

    func run(_ script: [String]) {
        describe()
        for line in script {
            if outcome != .playing { break }
            print("> " + line)
            let command = parseCommand(copy line)
            if command != .look && command != .inventory && command != .score && command != .help {
                player.moves += 1
            }
            switch command {
            case .go(let d): move(d)
            case .look:
                world.room(player.location).visits = 0
                describe()
            case .take(let name): take(name)
            case .drop(let name): drop(name)
            case .inventory: say(player.inventoryText())
            case .score: say("Score \(player.score) of \(world.totalPoints + player.score) in \(player.moves) moves.")
            case .save: save()
            case .restore: restore()
            case .help: say("Try: n/s/e/w/u/d, take X, drop X, inventory, score, save, restore, quit.")
            case .quit: outcome = .quit
            case .unknown(let text): say("I don't understand \"\(text)\".")
            }
            if player.has("crown") && player.location == "gate" {
                say("You carry the crown out through the gate. You win!")
                outcome = .won
            }
            if player.moves >= turnLimit && outcome == .playing {
                say("Night falls. The game is over.")
                outcome = .quit
            }
        }
    }
}

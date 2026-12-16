// Enums with methods and a small game simulation: tic-tac-toe with a Player enum, a board
// of optional players, win detection over precomputed lines, and a scripted match.
enum Player {
    case x, o
    var other: Player { self == .x ? .o : .x }
    var mark: String { self == .x ? "X" : "O" }
}

enum Outcome {
    case won(Player)
    case draw
    case ongoing
}

struct Board {
    var squares: [Player?] = Array(repeating: nil, count: 9)
    static let lines = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]]

    mutating func play(_ p: Player, at i: Int) -> Bool {
        if i < 0 || i >= 9 || squares[i] != nil {
            return false
        }
        squares[i] = p
        return true
    }

    var outcome: Outcome {
        for line in Board.lines {
            if let a = squares[line[0]], squares[line[1]] == a, squares[line[2]] == a {
                return .won(a)
            }
        }
        return squares.contains { $0 == nil } ? .ongoing : .draw
    }

    func render() -> String {
        var rows: [String] = []
        for r in 0..<3 {
            var cells: [String] = []
            for c in 0..<3 {
                cells.append(squares[r * 3 + c]?.mark ?? "\(r * 3 + c)")
            }
            rows.append(cells.joined(separator: "|"))
        }
        return rows.joined(separator: "\n")
    }
}

func describe(_ o: Outcome) -> String {
    switch o {
    case .won(let p): return "\(p.mark) wins"
    case .draw: return "draw"
    case .ongoing: return "ongoing"
    }
}

func playGame(_ moves: [Int]) {
    var board = Board()
    var turn = Player.x
    var rejected = 0
    for m in moves {
        if case .ongoing = board.outcome {
            if board.play(turn, at: m) {
                turn = turn.other
            } else {
                rejected += 1
            }
        }
    }
    print(board.render())
    print(describe(board.outcome), "rejected:", rejected)
}

playGame([4, 0, 4, 8, 2, 6, 3, 5, 7, 1])
playGame([0, 3, 1, 4, 2, 5])
playGame([0, 1, 2, 4, 3, 5, 7, 6, 8])

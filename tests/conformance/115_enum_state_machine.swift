// Ownership: a dictionary subscript takes its key by value in rustyswift, so the key is passed as `copy item` (valid Swift 5.9+).
// An enum-based state machine with associated values: a vending machine with mutating
// transitions, invalid transitions reported, and a log of states printed with qualification.
enum VendState: Equatable {
    case idle
    case collecting(cents: Int)
    case vending(item: String, change: Int)
    case outOfOrder(reason: String)
}

enum Input {
    case coin(Int)
    case select(String)
    case cancel
    case kick
}

struct Machine {
    var state = VendState.idle
    var prices = ["cola": 125, "chips": 75]
    var stock = ["cola": 1, "chips": 5]
    var bank = 0
    var history: [VendState] = []

    mutating func send(_ input: Input) -> String {
        history.append(state)
        switch (state, input) {
        case (.outOfOrder, _):
            return "out of order"
        case (.idle, .coin(let c)), (.vending, .coin(let c)):
            state = .collecting(cents: c)
            return "credit \(c)"
        case (.collecting(let have), .coin(let c)):
            state = .collecting(cents: have + c)
            return "credit \(have + c)"
        case (.collecting(let have), .select(let item)):
            guard let price = prices[copy item] else {
                return "unknown \(item)"
            }
            guard stock[copy item, default: 0] > 0 else {
                return "sold out"
            }
            guard have >= price else {
                return "need \(price - have) more"
            }
            stock[copy item]! -= 1
            bank += price
            state = .vending(item: copy item, change: have - price)
            return "vend \(item)"
        case (.collecting(let have), .cancel):
            state = .idle
            return "refund \(have)"
        case (_, .kick):
            state = .outOfOrder(reason: "kicked")
            return "ouch"
        case (_, .select), (_, .cancel):
            return "insert coins first"
        }
    }
}

var m = Machine()
let inputs: [Input] = [
    .select("cola"), .coin(100), .select("cola"), .coin(50), .select("water"), .select("cola"),
    .coin(25), .select("cola"), .cancel, .coin(100), .select("chips"), .kick, .coin(5),
]
for i in inputs {
    print(m.send(i))
}
print(m.bank, m.stock["cola"]!, m.stock["chips"]!)
print(m.state)
print(m.history.filter { if case .vending = $0 { return true } else { return false } })
print(m.history.count, m.history.first == .idle, m.history.contains(.collecting(cents: 150)))

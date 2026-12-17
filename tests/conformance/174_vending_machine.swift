// Ownership: the state is copied into the switched tuple with `copy self`, and the item name
// is copied into the new state (valid Swift 5.9+).
// An enum state machine: a vending machine whose states carry associated values, transitions
// in a mutating method that switches over (state, event) tuples, and a replayed event list.
enum Event {
    case coin(Int)
    case select(String)
    case refund
}

enum Machine {
    case idle
    case collecting(Int)
    case dispensing(String, change: Int)

    mutating func handle(_ e: Event, prices: borrowing [String: Int]) -> String {
        switch (copy self, e) {
        case (.idle, .coin(let c)):
            self = .collecting(c)
            return "credit \(c)"
        case (.collecting(let have), .coin(let c)):
            self = .collecting(have + c)
            return "credit \(have + c)"
        case (.collecting(let have), .select(let item)):
            guard let p = prices[item] else {
                return "unknown \(item)"
            }
            if have < p {
                return "need \(p - have) more"
            }
            self = .dispensing(copy item, change: have - p)
            return "dispense \(item), change \(have - p)"
        case (.collecting(let have), .refund):
            self = .idle
            return "refund \(have)"
        case (.dispensing, _):
            self = .idle
            return "reset"
        default:
            return "ignored"
        }
    }
}

let prices = ["cola": 150, "chips": 100]
var m = Machine.idle
let events: [Event] = [.select("cola"), .coin(100), .select("cola"), .select("gum"), .coin(100), .select("cola"), .coin(5), .coin(25), .refund, .refund]
for e in events {
    print(m.handle(e, prices: prices))
}
if case .idle = m {
    print("idle at end")
}

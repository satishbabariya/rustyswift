// Ownership: `borrowing` and `copy` (valid Swift 5.9+) share the lock code without moving it.
// A state machine with its states, events and transition record nested in the machine; a
// nested type of a nested type (`Door.Lock.Code`); a private nested helper used only inside.
struct Door {
    enum State: String {
        case open, closed, locked
    }

    enum Event {
        case push, pull, lock(Lock.Code), unlock(Lock.Code)
    }

    struct Lock {
        struct Code: Equatable {
            let digits: [Int]
        }
        let code: Code
    }

    struct Transition: CustomStringConvertible {
        let from: State
        let to: State
        var description: String { "\(from.rawValue) -> \(to.rawValue)" }
    }

    private struct Rules {
        static func next(_ state: State, _ event: Event, _ lock: borrowing Lock) -> State? {
            switch (state, event) {
            case (.open, .push): return .closed
            case (.closed, .pull): return .open
            case (.closed, .lock(let c)) where c == lock.code: return .locked
            case (.locked, .unlock(let c)) where c == lock.code: return .closed
            default: return nil
            }
        }
    }

    var state: State = .open
    let lock: Lock
    var history: [Transition] = []
    var rejected = 0

    init(code: [Int]) {
        lock = Lock(code: Lock.Code(digits: code))
    }

    mutating func handle(_ event: Event) {
        if let next = Rules.next(state, event, lock) {
            history.append(Transition(from: state, to: next))
            state = next
        } else {
            rejected += 1
        }
    }
}

var door = Door(code: [1, 2, 3])
let right = Door.Lock.Code(digits: [1, 2, 3])
let wrong = Door.Lock.Code(digits: [9, 9, 9])
let events: [Door.Event] = [.pull, .push, .lock(wrong), .lock(copy right), .pull, .unlock(right), .pull]
for e in events {
    door.handle(e)
}
print(door.state.rawValue, door.rejected)
print(door.history)
let s: Door.State = .locked
print(s, Door.State(rawValue: "closed") == .closed)

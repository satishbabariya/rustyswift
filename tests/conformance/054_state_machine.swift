// A state machine driven by switching over (state, event) pairs.
enum State: String {
    case idle, running, paused, stopped
}

enum Event {
    case start, pause, resume, stop
}

func transition(_ s: State, _ e: Event) -> State? {
    switch (s, e) {
    case (.idle, .start): return .running
    case (.running, .pause): return .paused
    case (.paused, .resume): return .running
    case (.running, .stop), (.paused, .stop): return .stopped
    default: return nil
    }
}

// Ownership: enums are not implicitly copyable in rustyswift, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    var state = State.idle
    let events: [Event] = [.start, .pause, .start, .resume, .stop, .start]
    for e in events {
        if let next = transition(copy state, copy e) {
            print("\(state.rawValue) -> \(next.rawValue)")
            state = next
        } else {
            print("ignored \(e) in \(state)")
        }
    }
    print("final: \(state)")
}

run()

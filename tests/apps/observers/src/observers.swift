class Observer {
    let name: String
    var seen: [String] = []
    var tokens: Set<Token> = []
    init(name: String) { self.name = name; print("+ \(name)") }
    func handle(_ e: Event) { seen.append(e.description) }
    func watch(_ bus: Bus, _ topic: String) {
        let t = bus.subscribe(topic) { [weak self] e in
            guard let self else { print("  (dead observer for \(topic))"); return }
            self.handle(e)
        }
        tokens.insert(t)
    }
    func stopAll() { for t in tokens { t.cancel() }; tokens.removeAll() }
    deinit { print("- \(name) saw \(seen.count)") }
}

final class Auditor: Observer {
    var users: Set<String> = []
    override func handle(_ e: Event) {
        super.handle(e)
        switch e {
        case .login(let u): users.insert(u)
        case .logout(let u): users.remove(u)
        default: break
        }
    }
}

final class Counter: Observer {
    private(set) var ticks = 0
    var onThreshold: ((Int) -> Void)?
    let threshold: Int
    init(name: String, threshold: Int) { self.threshold = threshold; super.init(name: name) }
    override func handle(_ e: Event) {
        guard case .tick(let n) = e else { return }
        ticks += n
        super.handle(e)
        if ticks >= threshold { onThreshold?(ticks) }
    }
}

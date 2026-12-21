final class Bus {
    typealias Handler = (Event) -> Void
    private var handlers: [String: [(Token, Handler)]] = [:]
    private var nextID = 1
    private(set) var delivered = 0
    private var history: [Event] = []

    @discardableResult
    func subscribe(_ topic: String, replay: Bool = false, _ handler: @escaping Handler) -> Token {
        let t = Token(id: nextID, topic: topic, bus: self)
        nextID += 1
        handlers[topic, default: []].append((t, handler))
        if replay {
            for e in history where e.topic == topic { handler(e) }
        }
        return t
    }

    func unsubscribe(_ token: Token) {
        handlers[token.topic]?.removeAll { $0.0 == token }
        if handlers[token.topic]?.isEmpty == true { handlers[token.topic] = nil }
    }

    func publish(_ e: Event) {
        history.append(e)
        let hs = handlers[e.topic] ?? []
        for (_, h) in hs {
            h(e)
            delivered += 1
        }
    }

    var topics: [String] { handlers.keys.sorted() }
    func count(_ topic: String) -> Int { handlers[topic]?.count ?? 0 }
    deinit { print("bus gone after \(delivered) deliveries") }
}

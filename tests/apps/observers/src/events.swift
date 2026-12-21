enum Event: CustomStringConvertible, Equatable {
    case login(user: String)
    case logout(user: String)
    case message(from: String, text: String)
    case tick(Int)

    var description: String {
        switch self {
        case .login(let u): return "login(\(u))"
        case .logout(let u): return "logout(\(u))"
        case let .message(from, text): return "message(\(from): \(text))"
        case .tick(let n): return "tick(\(n))"
        }
    }

    var topic: String {
        switch self {
        case .login, .logout: return "session"
        case .message: return "chat"
        case .tick: return "clock"
        }
    }
}

final class Token: Hashable, CustomStringConvertible {
    let id: Int
    let topic: String
    private weak var bus: Bus?
    init(id: Int, topic: String, bus: Bus) { self.id = id; self.topic = topic; self.bus = bus }
    func cancel() { bus?.unsubscribe(self) }
    static func == (a: Token, b: Token) -> Bool { a.id == b.id }
    func hash(into h: inout Hasher) { h.combine(id) }
    var description: String { "#\(id)/\(topic)" }
}

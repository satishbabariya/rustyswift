public enum Priority: Int, Comparable, CaseIterable {
    case low = 0, medium, high
    public static func < (a: Priority, b: Priority) -> Bool { a.rawValue < b.rawValue }
}

public protocol Event {
    var name: String { get }
    var priority: Priority { get }
}

extension Event {
    public var label: String { "[\(priority)] \(name)" }
    public func isUrgent() -> Bool { priority == .high }
}

public struct Stack<Element> {
    private var items: [Element] = []
    public init() {}
    public mutating func push(_ x: Element) { items.append(x) }
    public mutating func pop() -> Element? { items.popLast() }
    public var count: Int { items.count }
    public var isEmpty: Bool { items.isEmpty }
    public func peek() -> Element? { items.last }
}

extension Stack: CustomStringConvertible {
    public var description: String { "Stack(\(items.count))" }
}

public final class EventBus {
    public static let shared = EventBus()
    public private(set) var log: [String] = []
    private var handlers: [String: [(String) -> Void]] = [:]
    public init() {}
    public func on(_ topic: String, _ handler: @escaping (String) -> Void) {
        handlers[topic, default: []].append(handler)
    }
    public func emit(_ topic: String, _ payload: String) {
        log.append("\(topic):\(payload)")
        for h in handlers[topic] ?? [] { h(payload) }
    }
}

public func maxBy<T, K: Comparable>(_ xs: [T], _ key: (T) -> K) -> T? {
    var best: T? = nil
    var bestK: K? = nil
    for x in xs {
        let k = key(x)
        if bestK == nil || k > bestK! { best = x; bestK = k }
    }
    return best
}

public let kitVersion = "1.2.0"
public var kitCounter = 0
public func bumpCounter() -> Int { kitCounter += 1; return kitCounter }

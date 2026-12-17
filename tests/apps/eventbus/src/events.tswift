enum Topic: String, CaseIterable, Comparable {
    case order, payment, shipping, audit

    static func < (a: Topic, b: Topic) -> Bool {
        Topic.allCases.firstIndex(of: a)! < Topic.allCases.firstIndex(of: b)!
    }
}

struct Event: CustomStringConvertible {
    let id: Int
    let topic: Topic
    let name: String
    let amount: Int
    var tags: [String] = []

    var description: String {
        let t = tags.isEmpty ? "" : " [" + tags.joined(separator: ",") + "]"
        return "#\(id) \(topic.rawValue).\(name)(\(amount))\(t)"
    }
}

/// What a handler asks the bus to do next.
enum Outcome {
    case proceed
    case stopPropagation
    case unsubscribe
}

/// A subscriber. Its behaviour lives in closures, so listeners can be built on the fly.
protocol Listener {
    var name: String { get }
    var priority: Int { get }
    var accepts: (Event) -> Bool { get }
    var handle: (Event) -> Outcome { get }
}

extension Listener {
    var priority: Int { 0 }
}

/// A listener made of two closures.
struct ClosureListener: Listener {
    let name: String
    let priority: Int
    let accepts: (Event) -> Bool
    let handle: (Event) -> Outcome

    init(_ name: String, priority: Int = 0, where accepts: @escaping (Event) -> Bool = { _ in true }, handle: @escaping (Event) -> Outcome) {
        self.name = name
        self.priority = priority
        self.accepts = accepts
        self.handle = handle
    }
}

/// Collects what it sees; a class, so the test can read its state afterwards.
final class Recorder: Listener {
    let name: String
    let topics: Set<Topic>
    private(set) var seen: [String] = []

    init(name: String, topics: Set<Topic>) {
        self.name = name
        self.topics = topics
    }

    var accepts: (Event) -> Bool {
        let wanted = topics
        return { wanted.contains($0.topic) }
    }

    var handle: (Event) -> Outcome {
        { [weak self] event in
            self?.seen.append(event.description)
            return .proceed
        }
    }
}

/// Stops large payments from reaching listeners of lower priority.
struct FraudGuard: Listener {
    let name = "fraud-guard"
    let limit: Int
    var priority: Int { 100 }
    var accepts: (Event) -> Bool { { $0.topic == .payment } }
    var handle: (Event) -> Outcome {
        let limit = limit
        return { event in
            if event.amount > limit {
                print("    fraud-guard blocks \(event)")
                return .stopPropagation
            }
            return .proceed
        }
    }
}

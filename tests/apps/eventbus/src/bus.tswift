struct Subscription: Hashable {
    let id: Int
}

final class EventBus {
    private var listeners: [(Subscription, any Listener)] = []
    private var nextID = 1
    private var nextEvent = 1
    private(set) var history: [Event] = []
    private var transforms: [(Event) -> Event] = []
    private(set) var delivered: [String: Int] = [:]
    var trace = false

    @discardableResult
    func subscribe(_ listener: any Listener) -> Subscription {
        let s = Subscription(id: nextID)
        nextID += 1
        listeners.append((copy s, listener))
        // highest priority first; equal priorities keep subscription order
        listeners.sort { a, b in
            a.1.priority != b.1.priority ? a.1.priority > b.1.priority : a.0.id < b.0.id
        }
        return s
    }

    @discardableResult
    func on(_ topic: Topic, _ name: String, perform: @escaping (Event) -> Void) -> Subscription {
        subscribe(ClosureListener(name, where: { $0.topic == topic }) { event in
            perform(event)
            return .proceed
        })
    }

    /// A listener that runs for the first matching event only.
    @discardableResult
    func once(_ topic: Topic, _ name: String, perform: @escaping (Event) -> Void) -> Subscription {
        subscribe(ClosureListener(name, where: { $0.topic == topic }) { event in
            perform(event)
            return .unsubscribe
        })
    }

    func unsubscribe(_ s: Subscription) -> Bool {
        let before = listeners.count
        listeners.removeAll { $0.0 == s }
        return listeners.count < before
    }

    func addTransform(_ t: @escaping (Event) -> Event) {
        transforms.append(t)
    }

    var listenerNames: [String] { listeners.map { $0.1.name } }

    @discardableResult
    func publish(_ topic: Topic, _ name: String, amount: Int = 0) -> Int {
        var event = Event(id: nextEvent, topic: topic, name: name, amount: amount)
        nextEvent += 1
        for t in transforms {
            event = t(event)
        }
        history.append(event)
        if trace { print("  publish \(event)") }
        var handled = 0
        var finished: [Subscription] = []
        for (sub, listener) in listeners {
            guard listener.accepts(copy event) else { continue }
            handled += 1
            delivered[listener.name, default: 0] += 1
            let outcome = listener.handle(copy event)
            if case .unsubscribe = outcome {
                finished.append(sub)
            }
            if case .stopPropagation = outcome {
                break
            }
        }
        for s in finished {
            _ = unsubscribe(s)
        }
        return handled
    }

    /// Sends the recorded events of one topic to a single listener.
    func replay(_ topic: Topic, to listener: any Listener) -> Int {
        var count = 0
        for event in borrow history where event.topic == topic && listener.accepts(copy event) {
            _ = listener.handle(copy event)
            count += 1
        }
        return count
    }
}

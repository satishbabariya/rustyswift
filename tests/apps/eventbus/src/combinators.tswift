/// Building listeners out of other listeners: any listener can be narrowed or adapted.
extension Listener {
    /// The same listener, narrowed by one more condition.
    func filtered(_ name: String, by extra: @escaping (Event) -> Bool) -> ClosureListener {
        let accepts = self.accepts
        return ClosureListener(name, priority: priority, where: { accepts(copy $0) && extra($0) }, handle: handle)
    }

    /// The same listener, with each event changed first.
    func mapped(_ name: String, _ change: @escaping (Event) -> Event) -> ClosureListener {
        let accepts = self.accepts
        let handle = self.handle
        let changeFirst = copy change
        return ClosureListener(name, priority: priority, where: { accepts(change($0)) }) { handle(changeFirst($0)) }
    }
}

/// Counts per key; shared by the closures of the listeners built from it.
final class Counter {
    private(set) var counts: [String: Int] = [:]

    func bump(_ key: String) {
        counts[key, default: 0] += 1
    }

    var summary: String {
        counts.keys.sorted().map { "\($0):\(counts[$0]!)" }.joined(separator: " ")
    }
}

/// Lets through at most `limit` events per topic; later ones are counted as dropped.
func throttle(_ name: String, limit: Int, counter: Counter, then inner: any Listener) -> ClosureListener {
    let innerHandle = inner.handle
    let seen = Counter()
    return ClosureListener(name, priority: inner.priority, where: inner.accepts) { event in
        seen.bump(event.topic.rawValue)
        if seen.counts[event.topic.rawValue]! > limit {
            counter.bump("dropped")
            return .proceed
        }
        counter.bump("passed")
        return innerHandle(event)
    }
}

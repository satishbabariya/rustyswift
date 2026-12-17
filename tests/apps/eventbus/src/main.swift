/// What the handlers below record. A class: escaping closures share it (rustyswift closures copy
/// captured variables instead of sharing them).
final class Ledger {
    var orders: [String] = []
    var revenue = 0
    var caughtUp: [Int] = []
}

let bus = EventBus()
let ledger = Ledger()

let audit = Recorder(name: "auditor", topics: [.order, .payment])
bus.subscribe(copy audit)
bus.subscribe(FraudGuard(limit: 500))
let orders = copy ledger
bus.on(.order, "order-log") { orders.orders.append("order \($0.name) \($0.amount)") }
let payments = copy ledger
bus.on(.payment, "revenue") { payments.revenue += $0.amount }
bus.once(.shipping, "first-shipment") { print("    first shipment: \($0)") }
let counter = bus.subscribe(ClosureListener("big-spender", priority: 5, where: { $0.amount >= 100 }) { event in
    print("    big event \(event.name) for \(event.amount)")
    return .proceed
})

// every event gets a tag naming its size, then large ones get flagged
bus.addTransform { e in
    var e = e
    e.tags.append(e.amount >= 100 ? "large" : "small")
    return e
}
bus.addTransform { e in
    guard e.amount > 500 else { return e }
    var flagged = e
    flagged.tags.append("review")
    return flagged
}

print("listeners:", bus.listenerNames.joined(separator: ", "))
bus.trace = true
print("handled:", bus.publish(.order, "created", amount: 120))
print("handled:", bus.publish(.payment, "card", amount: 120))
print("handled:", bus.publish(.payment, "wire", amount: 900))
print("handled:", bus.publish(.shipping, "label"))
print("handled:", bus.publish(.shipping, "dispatched"))
print("handled:", bus.publish(.audit, "nightly", amount: 3))

print("unsubscribe big-spender:", bus.unsubscribe(copy counter), "again:", bus.unsubscribe(counter))
bus.trace = false
for amount in [40, 260, 75] {
    bus.publish(.payment, "card", amount: amount)
}
bus.publish(.order, "cancelled", amount: 120)

print("listeners:", bus.listenerNames.joined(separator: ", "))
print("order log:", ledger.orders)
print("revenue:", ledger.revenue)
print("auditor saw \(audit.seen.count):")
for line in audit.seen { print("  ", line) }
let byListener = bus.delivered.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }
print("deliveries:", byListener.joined(separator: " "))

// a late subscriber catches up on what it missed
let catchUp = copy ledger
let late = ClosureListener("late", where: { $0.amount > 50 }) { e in
    catchUp.caughtUp.append(e.id)
    return .proceed
}
print("replayed:", bus.replay(.payment, to: copy late), "ids:", ledger.caughtUp)

let byTopic = Dictionary(grouping: bus.history, by: { $0.topic })
for topic in byTopic.keys.sorted() {
    let events = byTopic[topic] ?? []
    let total = events.reduce(0) { $0 + $1.amount }
    print("\(topic.rawValue): \(events.count) events, total \(total)")
}
let listeners: [any Listener] = [audit, FraudGuard(limit: 1), late]
let probe = Event(id: 0, topic: .payment, name: "probe", amount: 10)
for l in listeners {
    print("\(l.name) (priority \(l.priority)) accepts probe: \(l.accepts(copy probe))")
}

// listeners built from listeners
let stats = Counter()
let fresh = EventBus()
let tally = copy stats
let innerTally = copy stats
let base = ClosureListener("base") { e in
    tally.bump("\(e.topic.rawValue)-\(e.amount)")
    return .proceed
}
fresh.subscribe(base.filtered("only-large", by: { $0.amount >= 100 }))
fresh.subscribe(base.mapped("doubled") { e in
    var e = e
    e = Event(id: e.id, topic: e.topic, name: e.name, amount: e.amount * 2, tags: e.tags)
    return e
})
let gate = Counter()
fresh.subscribe(throttle("throttled", limit: 2, counter: copy gate, then: ClosureListener("inner", where: { $0.topic == .order }) { _ in
    innerTally.bump("inner")
    return .proceed
}))
for (topic, amount) in [(Topic.order, 50), (.order, 150), (.payment, 70), (.order, 10), (.order, 300)] {
    fresh.publish(topic, "x", amount: amount)
}
print("stats:", stats.summary)
print("gate:", gate.summary)

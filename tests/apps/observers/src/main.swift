// An observer bus: typed events, subscriptions with tokens, [weak self] closures, deinit logging.

func run() {
    let bus = Bus()
    var transcript: [String] = []
    let all = bus.subscribe("chat") { e in
        if case let .message(from, text) = e { transcript.append("\(from)> \(text)") }
    }
    let auditor = Auditor(name: "auditor")
    auditor.watch(bus, "session")
    auditor.watch(bus, "chat")
    do {
        let temp = Observer(name: "temp")
        temp.watch(bus, "session")
        bus.publish(.login(user: "ann"))
        print("temp saw", temp.seen)
    }
    bus.publish(.login(user: "bob"))
    bus.publish(.message(from: "ann", text: "hi"))
    var fired: [Int] = []
    let counter = Counter(name: "counter", threshold: 5)
    counter.onThreshold = { [unowned counter] total in
        fired.append(total)
        if total >= 7 { counter.stopAll() }
    }
    counter.watch(bus, "clock")
    for n in [2, 2, 2, 2] { bus.publish(.tick(n)) }
    bus.publish(.message(from: "bob", text: "bye"))
    bus.publish(.logout(user: "ann"))
    all.cancel()
    bus.publish(.message(from: "cy", text: "anyone?"))
    print("transcript", transcript)
    print("fired", fired, "ticks", counter.ticks)
    print("users", auditor.users.sorted())
    print("topics", bus.topics, bus.count("chat"), bus.count("clock"), bus.count("session"))
    var late: [String] = []
    bus.subscribe("session", replay: true) { late.append($0.description) }
    print("late", late)
    auditor.stopAll()
    print("after stop", bus.topics, auditor.tokens.count)
    print("auditor", auditor.seen.count, auditor.seen.last ?? "-")
}

run()
print("done")

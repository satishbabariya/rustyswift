// An event scheduler: events ordered by time, then priority, then insertion order; actions
// as an enum that can spawn, cancel and repeat events; a simulated clock; a report grouped
// by hour with Dictionary(grouping:).
// Ownership: names used again are passed as `copy` (valid Swift 5.9+ on locals).
enum Action: Equatable {
    case log(String)
    case spawn(name: String, delay: Int)
    case cancel(String)
    case repeatEvery(Int, times: Int)
}

struct Event: Comparable {
    let time: Int
    let priority: Int
    let seq: Int
    let name: String
    let action: Action

    static func < (a: Event, b: Event) -> Bool {
        (a.time, -a.priority, a.seq) < (b.time, -b.priority, b.seq)
    }
}

func clock(_ minutes: Int) -> String {
    let h = 8 + minutes / 60
    let m = minutes % 60
    return (h < 10 ? "0" : "") + "\(h):" + (m < 10 ? "0" : "") + "\(m)"
}

struct Scheduler {
    private(set) var queue: [Event] = []
    private var nextSeq = 0
    private var cancelled: Set<String> = []
    private(set) var now = 0
    private(set) var log: [(Int, String)] = []
    private(set) var processed = 0

    mutating func schedule(_ name: String, at time: Int, priority: Int = 0, _ action: Action) {
        let e = Event(time: time, priority: priority, seq: nextSeq, name: name, action: action)
        nextSeq += 1
        let idx = queue.firstIndex(where: { e < $0 }) ?? queue.count
        queue.insert(e, at: idx)
    }

    mutating func record(_ text: String) {
        log.append((now, "\(clock(now)) \(text)"))
    }

    mutating func run(until limit: Int) {
        while let first = queue.first, first.time <= limit {
            let e = queue.removeFirst()
            now = e.time
            if cancelled.contains(e.name) {
                record("\(e.name) skipped (cancelled)")
                continue
            }
            processed += 1
            switch e.action {
            case .log(let text):
                record("\(e.name): \(text)")
            case .spawn(let name, let delay):
                schedule(copy name, at: now + delay, priority: e.priority, .log("deploying"))
                record("\(e.name): spawned \(name) for \(clock(now + delay))")
            case .cancel(let target):
                cancelled.insert(copy target)
                record("\(e.name): cancelled \(target)")
            case .repeatEvery(let interval, let times):
                record("\(e.name) x\(times)")
                if times > 1 {
                    schedule(e.name, at: now + interval, priority: e.priority, .repeatEvery(interval, times: times - 1))
                }
            }
        }
        now = max(now, limit)
    }
}

var s = Scheduler()
s.schedule("standup", at: 0, priority: 1, .log("daily standup"))
s.schedule("coffee", at: 0, priority: 5, .log("coffee first"))
s.schedule("build", at: 15, priority: 2, .spawn(name: "deploy", delay: 30))
s.schedule("ping", at: 10, .repeatEvery(20, times: 3))
s.schedule("lunch", at: 240, priority: 3, .log("lunch"))
s.schedule("cleanup", at: 50, priority: 1, .cancel("lunch"))
s.schedule("deploy-check", at: 45, priority: 9, .log("check before deploy"))
s.schedule("review", at: 130, .log("code review"))
print("pending:", s.queue.map { "\($0.name)@\(clock($0.time))" })
s.run(until: 60)
print("now \(clock(s.now)), processed \(s.processed), pending \(s.queue.count)")
s.run(until: 300)
let entries = s.log
for (_, line) in copy entries {
    print(line)
}
let byHour = Dictionary(grouping: entries, by: { 8 + $0.0 / 60 })
print(byHour.keys.sorted().map { "\($0)h:\(byHour[$0]!.count)" })
print(s.processed, s.queue.isEmpty, clock(s.now))

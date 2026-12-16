// A discrete-event simulation on a binary min-heap: events ordered by time and then by
// insertion sequence, handlers that schedule more events, and a log of the processing order.
struct Event {
    let time: Int
    let seq: Int
    let name: String
}

struct MinHeap {
    var items: [Event] = []
    var isEmpty: Bool { items.isEmpty }
    func less(_ a: borrowing Event, _ b: borrowing Event) -> Bool {
        a.time != b.time ? a.time < b.time : a.seq < b.seq
    }
    mutating func push(_ e: Event) {
        items.append(e)
        var i = items.count - 1
        while i > 0 {
            let p = (i - 1) / 2
            if less(items[i], items[p]) {
                items.swapAt(i, p)
                i = p
            } else {
                break
            }
        }
    }
    mutating func pop() -> Event? {
        guard !items.isEmpty else {
            return nil
        }
        items.swapAt(0, items.count - 1)
        let top = items.removeLast()
        var i = 0
        while true {
            let l = 2 * i + 1
            let r = l + 1
            var m = i
            if l < items.count && less(items[l], items[m]) {
                m = l
            }
            if r < items.count && less(items[r], items[m]) {
                m = r
            }
            if m == i {
                break
            }
            items.swapAt(i, m)
            i = m
        }
        return top
    }
}

struct Scheduler {
    var heap = MinHeap()
    var seq = 0
    var log: [String] = []
    mutating func schedule(_ time: Int, _ name: String) {
        heap.push(Event(time: time, seq: seq, name: name))
        seq += 1
    }
    mutating func run() {
        while let e = heap.pop() {
            log.append("\(e.time):\(e.name)")
            if e.name == "start" {
                schedule(e.time + 5, "tick")
                schedule(e.time + 5, "tock")
            } else if e.name == "tick" && e.time < 15 {
                schedule(e.time + 5, "tick")
            }
        }
    }
}

var s = Scheduler()
s.schedule(10, "b")
s.schedule(0, "start")
s.schedule(10, "a")
s.schedule(3, "c")
s.run()
print(s.log)
print(s.seq, s.heap.isEmpty)

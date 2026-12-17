// A class can hold a std value that cannot be copied: a method call on a stored property of a
// Rust type runs on the property in place, not on a copy (#444)
final class Inbox {
    let rx: std.sync.mpsc.Receiver<Int>
    var backup: std.sync.mpsc.Receiver<Int>
    var seen = 0
    init(rx: std.sync.mpsc.Receiver<Int>, backup: std.sync.mpsc.Receiver<Int>) { self.rx = rx; self.backup = backup }
    func next() -> Int? { rx.try_recv().ok() }
    func nextSelf() -> Int? { self.rx.try_recv().ok() }
    func fromBackup() -> Int? {
        seen += 1
        return backup.try_recv().ok()
    }
}
let (tx, rx) = std.sync.mpsc.channel<Int>()
let (tx2, rx2) = std.sync.mpsc.channel<Int>()
tx.send(7).unwrap()
tx.send(8).unwrap()
tx2.send(9).unwrap()
let inbox = Inbox(rx: rx, backup: rx2)
print(inbox.next()!, inbox.nextSelf()!, inbox.next() == nil, inbox.fromBackup()!, inbox.backup.try_recv().is_err(), inbox.seen)
final class Queue {
    var items = std.collections.VecDeque<Int>.new()
    func add(_ x: Int) { items.push_back(x); items.push_back(Int(items.len())) }
}
let q = Queue()
q.add(5)
print(q.items.len(), q.items.front())
// a class init filling a property of non-copyable values; a `let` of a Rust type
final class Workers {
    var handles: [std.thread.JoinHandle<Int>] = []
    let started: std.time.Instant = std.time.Instant.now()
    init(count: Int) {
        for i in 0..<count {
            handles.append(std.thread.spawn { i * i })
        }
    }
    func total() -> Int {
        var sum = 0
        while let h = handles.popLast() {
            sum += h.join().unwrap()
        }
        return sum
    }
}
let w = Workers(count: 4)
print(w.total(), w.started.elapsed().as_secs() < 60)
// in init, the implicit property is changed in place
final class Bag {
    var items: [Int] = []
    init() {
        items.append(1)
        items.append(2)
    }
}
print(Bag().items)

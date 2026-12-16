// The observer pattern with weak references: a subject keeps its observers in WeakBox
// objects so that it never keeps them alive; dead boxes are pruned on each notification.
// Ownership: references handed to the subject are passed as `copy` (valid Swift 5.9+). Only the
// temporary logger reports its deinit, since top-level objects outlive the program in Swift.
protocol Observer: AnyObject {
    var id: String { get }
    func notify(_ event: String)
}

final class WeakBox {
    weak var value: (any Observer)?
    init(_ value: any Observer) { self.value = value }
}

final class Subject {
    private var boxes: [WeakBox] = []

    func attach(_ o: any Observer) {
        boxes.append(WeakBox(o))
    }

    func emit(_ event: String) {
        boxes.removeAll { $0.value == nil }
        print("emit \(event) to \(boxes.count)")
        for b in boxes {
            b.value?.notify(copy event)
        }
    }
}

final class Logger: Observer {
    let id: String
    var seen: [String] = []
    init(_ id: String) { self.id = id }
    func notify(_ event: String) {
        seen.append(event)
        print("  \(id) got \(event)")
    }
    deinit {
        if id == "temp" { print("  \(id) deinit after \(seen.count) events") }
    }
}

final class Counter: Observer {
    let id = "counter"
    var count = 0
    func notify(_ event: String) { count += event.count }
}

let subject = Subject()
let keep = Logger("keeper")
let counter = Counter()
subject.attach(copy keep)
subject.attach(copy counter)
var temp: Logger? = Logger("temp")
subject.attach((copy temp)!)
subject.emit("start")
temp = nil
subject.emit("middle")
subject.emit("end")
print("keeper saw \(keep.seen), counter \(counter.count)")

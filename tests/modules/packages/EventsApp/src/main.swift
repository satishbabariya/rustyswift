import Events

struct Alarm: Event {
    let name: String
    let priority: Priority
}

struct Note: Event {
    let name: String
    var priority: Priority { .low }
}

final class Cat: Animal {
    override func speak() -> String { "meow" }
}

let events: [any Event] = [Alarm(name: "fire", priority: .high), Note(name: "memo"), Alarm(name: "door", priority: .medium)]
for e in events {
    print(e.label, e.isUrgent())
}
let top = maxBy(events) { $0.priority }
print("top:", top!.name)

var s = Stack<Int>()
for i in 1...5 { s.push(i * i) }
print(s, s.peek() ?? -1)
while let x = s.pop() { if x < 5 { break } ; print("pop", x) }
print(s.count, s.isEmpty)

var received: [String] = []
EventBus.shared.on("ping") { received.append("got " + $0) }
EventBus.shared.emit("ping", "a")
EventBus.shared.emit("ping", "b")
EventBus.shared.emit("other", "c")
print(received)
print(EventBus.shared.log)

print(kitVersion, bumpCounter(), bumpCounter())
print(Priority.allCases.map { $0.rawValue }, Priority.allCases.sorted(by: >))
let sortedNames = events.sorted { $0.priority > $1.priority }.map(\.name)
print(sortedNames)
let p = Point(x: 1, y: 2) + Point(x: 3, y: 4)
print(p, [p], Point.origin)
let shapes: [Shape] = [.circle(center: p, radius: 2), .rect(.origin, Point(x: 3, y: 5))]
print(shapes.map(\.area), shapes.map { $0.area }.reduce(0, +))
print(shapes[1])
var st = MemStore<String, Int>()
st["a"] = 1
st["b"] = 2
st["a"] = 10
st["c"] = nil
print(st.dump(), st.keys)
st["b"] = nil
print(st.dump())
print([Point(x: 2, y: 2), Point(x: 4, y: 6)].centroid())
let animals: [Animal] = [Dog(name: "Rex"), Cat(name: "Tom"), Animal(name: "Generic")]
for a in animals { print(a.intro()) }
let seen: Set<Point> = [p, p, .origin]
print(seen.count, seen.contains(.origin))
print(EventBus.shared === EventBus.shared)

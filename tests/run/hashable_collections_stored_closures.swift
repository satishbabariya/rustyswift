// Hashable structs with Set and Dictionary stored properties
struct Tagged: Hashable {
    var name: String
    var tags: Set<String>
    var counts: [String: Int]
    var extra: Set<Int>?
}
var seen = Set<Tagged>()
seen.insert(Tagged(name: "a", tags: ["x", "y", "z"], counts: ["p": 1, "q": 2], extra: [1, 2]))
seen.insert(Tagged(name: "a", tags: ["z", "y", "x"], counts: ["q": 2, "p": 1], extra: [2, 1]))
seen.insert(Tagged(name: "a", tags: ["x"], counts: [:], extra: nil))
print(seen.count)
print(Tagged(name: "b", tags: [], counts: [:], extra: nil) == Tagged(name: "b", tags: [], counts: [:], extra: nil))

// a stored closure that changes a top-level variable
class Button {
    var onTap: (() -> Void)?
    var handlers: [(Int) -> Void] = []
    init(onTap: @escaping () -> Void) { self.onTap = onTap }
    func on(_ h: @escaping (Int) -> Void) { handlers.append(h) }
    func tap() { onTap?(); for h in handlers { h(10) } }
}
var taps = 0
var log: [String] = []
let b = Button(onTap: { taps += 1 })
b.on { log.append("got \($0)") }
b.tap()
b.onTap = { taps += 100; log.append("replaced") }
b.tap()
print(taps, log)

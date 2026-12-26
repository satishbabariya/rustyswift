// state machine + generic queue + protocol with static requirements + Comparable enum
enum Light: Int, Comparable, CaseIterable, CustomStringConvertible {
    case red, yellow, green
    static func < (a: Light, b: Light) -> Bool { a.rawValue < b.rawValue }
    var next: Light { Light(rawValue: (rawValue + 1) % Light.allCases.count)! }
    var description: String { switch self { case .red: "R"; case .yellow: "Y"; case .green: "G" } }
}
protocol Defaultable { static var defaultValue: Self { get } }
extension Int: Defaultable { static var defaultValue: Int { -1 } }
extension String: Defaultable { static var defaultValue: String { "?" } }
struct Queue<T> {
    private var inbox: [T] = [], outbox: [T] = []
    var isEmpty: Bool { inbox.isEmpty && outbox.isEmpty }
    var count: Int { inbox.count + outbox.count }
    mutating func enqueue(_ x: T) { inbox.append(x) }
    mutating func dequeue() -> T? {
        if outbox.isEmpty { outbox = inbox.reversed(); inbox.removeAll() }
        return outbox.popLast()
    }
}
extension Queue where T: Defaultable { mutating func dequeueOrDefault() -> T { dequeue() ?? T.defaultValue } }
var l = Light.red; var seq: [Light] = []
for _ in 0..<5 { seq.append(l); l = l.next }
print(seq, seq.max()!, seq.sorted(by: >), Light.allCases.filter { $0 > .red })
var q = Queue<Int>(); for i in 1...3 { q.enqueue(i * 10) }
print(q.dequeue()!, q.count); q.enqueue(99)
var drained: [Int] = []; while let x = q.dequeue() { drained.append(x) }
print(drained, q.dequeueOrDefault(), q.isEmpty)
var sq = Queue<String>(); sq.enqueue("a"); print(sq.dequeueOrDefault(), sq.dequeueOrDefault())
enum Door { case open, closed, locked(code: Int)
    mutating func handle(_ cmd: String, code: Int = 0) -> Bool {
        switch (self, cmd) {
        case (.open, "close"): self = .closed
        case (.closed, "open"): self = .open
        case (.closed, "lock"): self = .locked(code: code)
        case (.locked(let c), "unlock") where c == code: self = .closed
        default: return false
        }
        return true
    }
}
var door = Door.open
let cmds: [(String, Int)] = [("lock", 0), ("close", 0), ("lock", 42), ("open", 0), ("unlock", 7), ("unlock", 42), ("open", 0)]
print(cmds.map { door.handle($0.0, code: $0.1) }, door)

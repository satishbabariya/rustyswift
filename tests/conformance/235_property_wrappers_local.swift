// Property wrappers on local variables: in functions, methods and closures; reads, writes,
// compound assignment, `inout` (`&x`), `$x` and `_x`; deferred initialization, composition,
// generic wrappers, closures capturing the storage, and names that shadow a wrapped variable
@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>
    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
    var projectedValue: ClosedRange<Int> { range }
}

@propertyWrapper
struct Logged<Value> {
    private var stored: Value
    var projectedValue: [String] = []
    init(wrappedValue: Value) { stored = wrappedValue }
    var wrappedValue: Value {
        get { stored }
        set { projectedValue.append("\(stored) -> \(newValue)"); stored = newValue }
    }
}

@propertyWrapper
struct Zeroed {
    var wrappedValue: Int
    init() { wrappedValue = 0 }
}

@propertyWrapper
struct Uppercased {
    private var text: String = ""
    var wrappedValue: String {
        get { text }
        set { text = newValue.uppercased() }
    }
    init(wrappedValue: String) { self.wrappedValue = wrappedValue }
}

@propertyWrapper
final class Shared<Value> {
    var wrappedValue: Value
    init(wrappedValue: Value) { self.wrappedValue = wrappedValue }
}

@propertyWrapper
struct Box<T> {
    var wrappedValue: T
    var projectedValue: Box<T> { get { self } set { self = newValue } }
}

func addTen(_ n: inout Int) { n += 10 }
func shout(_ s: inout String) { s += "!" }

func basics() {
    @Clamped(0...10) var level = 5
    print(level, $level)
    level = 42
    print(level)
    level -= 3
    print(level)
    addTen(&level)
    print(level, _level.wrappedValue)
    level = -1
    print(level)

    @Logged var count = 1
    count += 1
    count *= 10
    print(count, $count)

    @Zeroed var hits: Int
    hits += 3
    print(hits)

    @Uppercased var name = "swift"
    print(name)
    shout(&name)
    name.append("x")
    print(name)
}

func deferred(_ flag: Bool) {
    @Logged var total: Int
    if flag {
        total = 1
    } else {
        total = 2
    }
    total += 5
    print(total, $total)
}

func composed() {
    @Logged @Uppercased var word = "a"
    word = "b"
    word += "c"
    print(word, $word)
}

func makeCounter() -> () -> Int {
    @Clamped(0...3) var n = 0
    return {
        n += 1
        return n
    }
}

func captures() {
    @Logged var x = 0
    let bump = { x += 1 }
    bump()
    bump()
    print(x, $x)
    let next = makeCounter()
    print(next(), next(), next(), next(), next())
}

func shadowing(_ items: [Int?]) {
    @Logged var x: Int? = 7
    if let x {
        print("unwrapped", x)
    }
    for x in [1, 2] {
        print("loop", x)
    }
    let show = { (x: Int) in print("param", x) }
    show(3)
    x = nil
    if let x {
        print("still", x)
    } else {
        print("nil now")
    }
    print($x.count)
    for case let v? in items {
        print("item", v)
    }
}

func reference() {
    @Shared var box = [1, 2]
    let other = _box
    box.append(3)
    print(other.wrappedValue, box)
}

struct Game {
    var score = 0
    mutating func play(_ moves: [Int]) {
        @Clamped(0...100) var points = 50
        for m in moves {
            points += m
        }
        score = points
    }
    func preview(_ m: Int) -> Int {
        @Clamped(0...100) var points = score
        points += m
        return points
    }
}

final class Player {
    var name: String
    init(name: String) { self.name = name }
    func greet() -> String {
        @Uppercased var text = "hi"
        text += " " + name
        return text
    }
}

func generic<T>(_ v: T) -> [T] {
    @Box var b = [v]
    b.append(v)
    return b
}
func flow(_ n: Int) -> Int {
    @Clamped(0...100) var acc = 0
    defer { print("acc", acc) }
    guard n > 0 else { return acc }
    var i = 0
    while acc < 50 && i < n {
        acc += 7
        i += 1
    }
    switch n {
    case 1:
        @Box var inner = acc
        inner *= 2
        return inner
    default:
        repeat { acc -= 1 } while acc > 40
    }
    return acc
}
func optional() {
    @Box var name: String? = "abc"
    print(name?.count ?? -1, name!.uppercased())
    name? += "d"
    print(name ?? "")
    $name = Box<String?>(wrappedValue: "zz")
    print(name ?? "")
}
func tuple() {
    @Box var pair = (1, "a")
    pair.0 += 1
    print(pair.0, pair.1)
}
class Node {
    var label = "n"
    var count = 0
    func local() -> Int {
        @Box var count = 10
        count += 1
        return count + self.count
    }
}
basics()
deferred(true)
deferred(false)
composed()
captures()
shadowing([1, nil, 3])
reference()
var g = Game()
g.play([30, 40, -5])
print(g.score, g.preview(10), g.preview(-200))
print(Player(name: "ann").greet())
let lines = [3, 30, -30].map { (d: Int) -> Int in
    @Clamped(0...10) var v = 5
    v += d
    return v
}
print(lines)
print(generic("x"), generic(2))
print(flow(0), flow(1), flow(20))
optional()
tuple()
print(Node().local())

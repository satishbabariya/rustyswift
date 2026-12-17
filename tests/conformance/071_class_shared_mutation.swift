// Classes: two references to one object, mutation through either, identity, a class holding a struct.
// Ownership: a second reference is made with `copy` (valid Swift 5.9+ on locals); Swift copies the reference implicitly.
final class Counter {
    var value = 0
    var log: [String] = []

    func bump(_ by: Int, note: String) {
        value += by
        log.append("\(note)+\(by)")
    }
}

struct Holder {
    let name: String
    let counter: Counter
}

func bumpTwice(_ c: borrowing Counter) {
    c.bump(1, note: "a")
    c.bump(2, note: "b")
}

struct Point {
    var x: Int
    var y: Int
}

final class Sprite {
    var pos = Point(x: 0, y: 0)
    var trail: [Point] = []

    func move(dx: Int, dy: Int) {
        trail.append(pos)
        pos.x += dx
        pos.y += dy
    }
}

func run() {
    let c = Counter()
    let alias = copy c
    alias.bump(5, note: "alias")
    c.bump(1, note: "orig")
    print(c.value, alias.value, c === alias)
    bumpTwice(c)
    print(alias.value, alias.log)

    let h1 = Holder(name: "h1", counter: copy c)
    let h2 = Holder(name: "h2", counter: copy c)
    h1.counter.bump(10, note: "h1")
    print(h2.name, h2.counter.value, h1.counter === h2.counter)

    let arr = [Counter(), Counter(), Counter()]
    for i in 0..<arr.count {
        arr[i].bump(i * 10, note: "i")
    }
    let firstRef = arr[0]
    firstRef.bump(7, note: "x")
    print(arr.map { $0.value }, firstRef === arr[0], arr[1] === arr[2])

    var cur = Counter()
    let keep = copy cur
    cur.bump(1, note: "first")
    cur = Counter()
    cur.bump(2, note: "second")
    print(keep.value, cur.value, keep === cur, keep !== cur)

    let s = Sprite()
    let s2 = copy s
    s.move(dx: 1, dy: 2)
    s2.move(dx: 3, dy: -1)
    s2.pos.x *= 10
    print(s.pos, s.trail.count)
    print(s.trail.map { "(\($0.x),\($0.y))" }.joined())
}

run()

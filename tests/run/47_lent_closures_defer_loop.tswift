// #129: forwarding a closure parameter twice (also recursively); #132: return under defer;
// #140: implicit rawValue; #148: function ending in `while true`
func apply(_ xs: [Int], _ f: (Int) -> Int) -> [Int] { xs.map(f) }
func applyTwice(_ xs: [Int], _ f: (Int) -> Int) -> [Int] { apply(apply(xs, f), f) }
print(applyTwice([1, 2], { $0 * 10 }))
func both(_ xs: [Int], _ f: (Int) -> Int) -> [[Int]] { [xs.map(f), xs.map(f)] }
print(both([1], { $0 + 1 }))

indirect enum Tree { case leaf(Int); case node(Tree, Tree) }
func walk(_ t: borrowing Tree, _ f: (Int) -> Void) {
    switch t {
    case .leaf(let v): f(v)
    case .node(let l, let r):
        walk(l, f)
        walk(r, f)
    }
}
var seen: [Int] = []
walk(.node(.leaf(1), .node(.leaf(2), .leaf(3))), { seen.append($0) })
print(seen)

func build() -> [String] {
    var log: [String] = []
    defer { log.append("done") }
    log.append("start")
    return log
}
print(build())

enum Planet: Int {
    case mercury = 1, venus, earth
    var label: String { "planet #\(rawValue)" }
}
print(Planet.earth.label)

func firstSquareAbove(_ n: Int) -> Int {
    var i = 0
    while true {
        if i * i > n { return i * i }
        i += 1
    }
}
var k = 0
while true {
    k += 1
    if k == 3 { break }
}
print(firstSquareAbove(10), k)

indirect enum J { case n(Int); case object([String: J]) }
func enc(_ j: borrowing J) -> String {
    switch j {
    case .n(let x): return "\(x)"
    case .object(let fields):
        let k = "a"
        return k + "=" + enc(fields[k]!)
    }
}
print(enc(.object(["a": .n(1)])))

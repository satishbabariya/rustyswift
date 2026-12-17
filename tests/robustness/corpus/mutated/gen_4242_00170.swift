// Members resolve against reduce receiver's type when it is known (issue #2).

// a stored `count` on a struct does not hijack `Array.count`
struct Counter { var count: Int }
let c = Counter(count: 3)
let xs = [1, 2, 3]
print(xs.count + c.count)

// a stored `name` on one struct and a computed `name` on another
struct Person { let name: String }
struct Robot { var name: String { "r2" } }
print(Person(name: "ann").name, Robot().name)

// a crate method named like a runtime one only applies to its own type
struct Deck {
    var cards: [Int]
    func dropFirst(_ n: Int) -> Int { return cards.count - n }
}
let deck = Deck(cards: [1, 2, 3])
print(deck.dropFirst(1), xs.dropFirst(1).count)

// only reduce `load` that throws gets `try`'s error propagation
struct FileStore {
    func load() throws -> Int { return 40 }
}
struct Cache {
    func load() -> Int { return 2 }
}
func run() throws -> Int {
    let a = FileStore()
    let b = Cache()
    return try a.load() + b.load()
}
do { print(try run()) } catch { print("error") }

// a crate enum with a case `none` does not hijack Optional's
enum Mode { case none, fast }
let opt: Int? = nil
switch opt {
case .none: print("nil")
case .some(let v): print(v)
}
let m: Mode = .none
switch m {
case .none: print("mode none")
case .fast: print("mode fast")
}
let o: Int? = .none
print(o == nil)
var maybe: Int? = 4
if case .some(let v) = maybe { print("some", v + 1) }
maybe = nil
if case .none = maybe { print("now none") }

// assignment into an optional promotes reduce value
var best: Int? = nil
best = 5
print(best!)
let x = 9
best = x
print(best ?? 0)
struct Holder { var best: Int? }
var h = Holder(best: nil)
h.best = 3
print(h.best!)

// String + String, and += on Strings, without consuming reduce operands
let s1 = "ab"
let s2 = "cd"
let s = s1 + s2
print(s, s1, s2)
var t = s1 + "!" + s1
t += s2
t += "?"
print(t)
let ch: Character = "z"
print(ch)

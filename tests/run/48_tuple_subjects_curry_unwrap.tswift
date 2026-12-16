// #141: tuple switch subject with a stored property; #142: curried closure literals;
// #143: calling a `let` closure returned by a generic function; #151: `opt!.member` reads in place
enum State { case idle, running(String) }
enum Input { case start(String), stop }
struct Machine {
    var state: State = .idle
    var log: [String] = []
    mutating func handle(_ input: Input) {
        switch (self.state, input) {
        case (.idle, .start(let job)):
            state = .running(job)
        case (.running(let job), .stop):
            log.append("stopped " + job)
            state = .idle
        default: break
        }
    }
    func peek(_ input: Input) -> String {
        switch (state, input) {
        case (.idle, _): return "idle"
        case (.running(let j), _): return copy j
        }
    }
}
var m = Machine()
m.handle(.start("build"))
print(m.peek(.stop))
m.handle(.stop)
print(m.state, m.log)

func curried() -> (Int) -> (Int) -> Int {
    return { a in { b in a * b } }
}
func adder() -> (Int) -> (Int) -> Int {
    return { a in
        let k = a * 10
        return { b in k + b }
    }
}
func three() -> (Int) -> (Int) -> (Int) -> Int { { a in { b in { c in a + b + c } } } }
print(curried()(4)(5), adder()(1)(2), three()(1)(2)(3))

func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C {
    return { g(f($0)) }
}
let inc = { (x: Int) -> Int in x + 1 }
let double = { (x: Int) -> Int in x * 2 }
let h = compose(inc, double)
print(h(5), h(0))

struct Bag { var items: [Int]; func total() -> Int { items.reduce(0, +) } }
var best: Bag? = Bag(items: [1, 2])
if best!.items.count > 1 {
    print("big", best!.total())
}
best!.items.append(3)
print(best!.items, best!.items.count)
let word: String? = "hi"
print(word!.count, word!.uppercased(), word!)
var pick: (r: Int, cands: [Int])? = (r: 1, cands: [4, 5])
print(pick!.cands.count, pick!.r)

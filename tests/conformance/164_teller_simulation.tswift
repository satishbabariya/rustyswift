// A queue simulation driven by a deterministic linear congruential generator (wrapping
// arithmetic on UInt64): customers arrive, the earliest-free teller (a class) serves each.
struct LCG {
    var state: UInt64
    mutating func next() -> UInt64 {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return state >> 33
    }
    mutating func below(_ n: Int) -> Int {
        Int(next() % UInt64(n))
    }
}

final class Teller {
    let name: String
    var busyUntil = 0
    var served = 0
    init(name: String) {
        self.name = name
    }
}

var rng = LCG(state: 42)
let tellers = [Teller(name: "A"), Teller(name: "B")]
var waits: [Int] = []
var clock = 0
for customer in 1...8 {
    clock += rng.below(4)
    let service = 2 + rng.below(5)
    var best = 0
    for i in 1..<tellers.count where tellers[i].busyUntil < tellers[best].busyUntil {
        best = i
    }
    let start = max(clock, tellers[best].busyUntil)
    waits.append(start - clock)
    tellers[best].busyUntil = start + service
    tellers[best].served += 1
    print("c\(customer) t=\(clock) -> \(tellers[best].name) start=\(start) end=\(tellers[best].busyUntil)")
}
print(tellers.map { "\($0.name):\($0.served)" }, waits, waits.reduce(0, +))

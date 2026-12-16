// trap: Simultaneous accesses to Counter.value
// Overlapping accesses to one property of a class trap at run time, as in Swift.

final class Counter {
    var value = 0

    func bump(_ other: inout Int) {
        other += 1
        value += 1
    }
}

func run() {
    let counter = Counter()
    var local = 0
    counter.bump(&local)
    print(counter.value, local)
    counter.bump(&counter.value)
    print("unreachable")
}

run()

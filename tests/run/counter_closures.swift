// One counter shared by several closures: every closure sees the same object.

final class Counter {
    var value = 0

    func increment(by step: Int) {
        value += step
    }
}

func makeIncrementer(_ counter: borrowing Counter, step: Int) -> () -> Void {
    let shared = copy counter
    return {
        shared.increment(by: step)
    }
}

func run() {
    let counter = Counter()
    // `var`: rustyswift lowers a returned closure to `impl FnMut`, which needs a mutable binding.
    var byOne = makeIncrementer(counter, step: 1)
    var byTen = makeIncrementer(counter, step: 10)
    byOne()
    byTen()
    byTen()
    let addHundred = {
        counter.value += 100
    }
    addHundred()
    print(counter.value)
    for _ in 0..<3 {
        byOne()
    }
    print(counter.value)
}

run()

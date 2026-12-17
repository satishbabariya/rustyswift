// `struct S: ~Copyable` is not `Clone` (#427), so it can hold values that cannot be copied, such
// as a thread's join handle; it moves, and `mutating` methods work as usual.
struct Workers: ~Copyable {
    var handles: [std.thread.JoinHandle<Int>] = []

    mutating func start(_ n: Int) {
        handles.append(std.thread.spawn { n * n })
    }

    mutating func total() -> Int {
        var sum = 0
        while let h = handles.popLast() {
            sum += h.join().unwrap()
        }
        return sum
    }
}

func finish(_ w: consuming Workers) -> Int {
    var w = w
    return w.total()
}

var w = Workers()
for i in 1...3 {
    w.start(i)
}
print(finish(w))

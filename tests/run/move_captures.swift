// A capture-list entry not used after the closure, and a `for` over a capture of a
// `thread.spawn` closure, take the value instead of copying it: a `Receiver` cannot be copied (#443)

func forOverCapture() {
    let (tx, rx) = std.sync.mpsc.channel<Int>()
    let worker = std.thread.spawn {
        var total = 0
        for n in rx {
            total += n
        }
        return total
    }
    for i in 1...4 {
        tx.send(i).unwrap()
    }
    drop(tx)
    print("sum", worker.join().unwrap())
}

func captureList() {
    let (tx, rx) = std.sync.mpsc.channel<Int>()
    let worker = std.thread.spawn { [rx] in
        rx.recv().unwrap() * 10
    }
    tx.send(2).unwrap()
    print("got", worker.join().unwrap())
}

// a capture that is used afterwards is still a copy
func usedAfter() {
    var xs = [1, 2]
    let f = { [xs] in xs.count }
    xs.append(3)
    print(f(), xs.count)
}

// a closure made in a loop copies on every iteration but the last use
func inLoop() {
    let base = [1, 2, 3]
    var fs: [() -> Int] = []
    for k in 0..<2 {
        fs.append({ [base] in base[k] })
    }
    print(fs.map { $0() }, base)
}

forOverCapture()
captureList()
usedAfter()
inLoop()

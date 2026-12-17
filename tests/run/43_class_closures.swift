// Closures in classes: [weak self], explicit self capture, closures stored in properties.
final class Timer {
    let name: String
    var ticks = 0
    var handler: (() -> Void)? = nil
    var log: [String] = []

    init(name: String) {
        self.name = name
        handler = { [weak self] in
            guard let self else { return }
            self.ticks += 1
        }
    }

    func fire() {
        if let h = handler {
            h()
        }
    }

    func leak() {
        handler = {
            self.ticks += 100
        }
    }

    func scaled(_ xs: [Int]) -> [Int] {
        xs.map { $0 * ticks }
    }

    func record() {
        let stamp = { (s: String) in "\(self.name):\(s)" }
        log.append(stamp("a"))
        log.append(stamp("b"))
    }

    deinit {
        print("timer \(name) gone")
    }
}

func run() {
    let t = Timer(name: "t1")
    t.fire()
    t.fire()
    print(t.ticks, t.scaled([1, 2, 3]))
    t.record()
    print(t.log)
    let u = Timer(name: "t2")
    u.leak()
    u.fire()
    print(u.ticks)
}

run()
print("end")

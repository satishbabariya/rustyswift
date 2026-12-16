// Closures that capture `self`: [weak self], [unowned self], strong captures that keep an object
// alive, and closures over a shared object stored in an array.
final class Button {
    let title: String
    var handlers: [(String) -> Void] = []

    init(title: String) {
        self.title = title
    }

    func onTap(_ h: @escaping (String) -> Void) {
        handlers.append(h)
    }

    func tap() {
        for h in handlers {
            h(title)
        }
    }
}

final class Controller {
    var taps = 0
    var names: [String] = []
    let button = Button(title: "OK")

    init() {
        button.onTap { [weak self] title in
            guard let self else { return }
            self.taps += 1
            self.names.append(title)
        }
        button.onTap { [unowned self] _ in
            self.taps += 10
        }
    }

    func makeReporter() -> () -> String {
        return { "taps=\(self.taps)" }
    }

    deinit {
        print("controller freed with \(taps) taps")
    }
}

func demo() {
    let c = Controller()
    c.button.tap()
    c.button.tap()
    let report = c.makeReporter()
    print(report())
    print(c.names)
}

demo()

func keepAlive() {
    var reporter: (() -> String)? = nil
    do {
        let c = Controller()
        c.button.tap()
        reporter = c.makeReporter()
        print("leaving scope")
    }
    print(reporter!())
    reporter = nil
    print("after reset")
}

keepAlive()

final class Tally {
    var n = 0
}

func tallies() {
    let t = Tally()
    var ops: [() -> Void] = []
    for k in 1...3 {
        ops.append { [t] in t.n += k }
    }
    ops.forEach { $0() }
    print(t.n, ops.count)
    for op in ops {
        op()
    }
    print(t.n)
}

tallies()

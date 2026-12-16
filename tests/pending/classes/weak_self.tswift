// Closures capturing `self`: [weak self] avoids a cycle between an object and its
// callback; [unowned self] for a closure that never outlives its object.

final class Button {
    let title: String
    var onTap: (() -> Void)? = nil

    init(title: String) {
        self.title = title
    }

    func tap() {
        if let action = onTap {
            action()
        }
    }
}

final class Panel {
    let name: String
    let button: Button
    var taps = 0

    init(name: String) {
        self.name = name
        self.button = Button(title: "OK")
        button.onTap = { [weak self] in
            guard let self else { return }
            self.taps += 1
            print("\(self.name) tapped \(self.taps)")
        }
    }

    func makeReporter() -> () -> String {
        return { [unowned self] in
            "\(self.name): \(self.taps) taps"
        }
    }

    deinit {
        print("panel \(name) deinit")
    }
}

func run() {
    var panel: Panel? = Panel(name: "main")
    panel!.button.tap()
    panel!.button.tap()
    var report = panel!.makeReporter()
    print(report())
    let button = panel!.button
    panel = nil
    button.tap()
    print(button.title, button.onTap == nil)
}

run()

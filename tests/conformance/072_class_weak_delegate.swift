// Delegation through a weak reference to a class-constrained protocol; the delegate goes away.
protocol DownloadDelegate: AnyObject {
    func progress(_ name: String, _ pct: Int)
    func finished(_ name: String)
}

final class Downloader {
    let name: String
    weak var delegate: DownloadDelegate?

    init(name: String) {
        self.name = name
    }

    func run(steps: Int) {
        for i in 1...steps {
            delegate?.progress(name, i * 100 / steps)
        }
        if let d = delegate {
            d.finished(name)
        } else {
            print("\(name): nobody listening")
        }
    }

    deinit {
        print("downloader \(name) freed")
    }
}

final class Screen: DownloadDelegate {
    var lines: [String] = []
    let id: Int

    init(id: Int) {
        self.id = id
    }

    func progress(_ name: String, _ pct: Int) {
        lines.append("\(name) \(pct)%")
    }

    func finished(_ name: String) {
        lines.append("\(name) done")
    }

    deinit {
        print("screen \(id) freed")
    }
}

func attach(_ d: borrowing Downloader, id: Int) {
    let screen = Screen(id: id)
    d.delegate = screen
    d.run(steps: 3)
    print(screen.lines)
    print(d.delegate != nil, d.delegate === screen)
}

func session() {
    let d = Downloader(name: "file.zip")
    attach(d, id: 1)
    print(d.delegate == nil)
    d.run(steps: 2)
    var keeper: Screen? = Screen(id: 2)
    d.delegate = keeper
    d.run(steps: 4)
    print(keeper!.lines.count, keeper!.lines.last!)
    keeper = nil
    d.run(steps: 1)
}

session()
print("end")

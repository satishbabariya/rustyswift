// The protocol, declared in one file and used in all of them.
protocol Animal {
    var name: String { get }
    func sound() -> String
}

extension Animal {
    func greet() -> String {
        "\(name) says \(sound())"
    }
}

// A `private` helper: every file can have its own.
private func helper() -> String { "animal" }

func kind() -> String { helper() }

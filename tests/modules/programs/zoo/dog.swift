struct Dog: Animal {
    var name: String
    func sound() -> String { "woof" }
}

// Extends a type declared in another file.
extension Cat {
    var lives: Int { 9 }
}

private func helper() -> String { "dog" }

func dogKind() -> String { helper() }

// A top-level constant used by a function in another file.
let legs = 4

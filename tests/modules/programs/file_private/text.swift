// A file-private name shadows nothing outside its file; `limit`, `count`, `helper`,
// `Box` and `Mode` are declared `private` in geometry.swift too.
private let limit = 20
private var count = 100
private func helper(_ n: Int) -> Int { n - limit }
private struct Box { var label: String }
private enum Mode { case fast }
func b() -> String {
    count += 1
    let limit = limit + 1
    let x = Box(label: "y\(helper(count))")
    if let count = Optional(count) { return "b \(limit) \(count) \(x) \(Mode.fast)" }
    return ""
}

// an internal name of the module, used by both files
func shared() -> String { "shared \(limit) \(Box(label: "s"))" }

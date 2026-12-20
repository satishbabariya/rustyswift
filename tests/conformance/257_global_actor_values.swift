// Global-actor isolation that is not an error: initializers and function values of the main
// actor used on it or with `await`, a closure literal of a `@MainActor` function type (its body
// is on the main actor), and the nonisolated overload of an isolated function.

@MainActor func mainOnly() -> Int { 41 }

@MainActor final class Screen {
    var title: String
    init(title: String) { self.title = title }
}

@MainActor struct Badge {
    var text = "badge"
}

func log(_ s: String) -> String { "log " + s }
@MainActor func log(_ x: Int) -> String { "main log \(x)" }

@MainActor func build() -> String {
    let screen = Screen(title: "home")
    let badge = Badge()
    let next: @MainActor () -> Int = { mainOnly() + 1 }
    return "\(screen.title) \(badge.text) \(next()) \(log(3))"
}

func away(_ update: @MainActor () -> Int) async -> String {
    let value = await update()
    let screen = await Screen(title: "away")
    let title = await screen.title
    return log("sync") + " \(value) " + title
}

func report() -> String {
    let format: @MainActor (Int) -> String = { n in "#\(n) of \(mainOnly())" }
    _ = format
    return log("nonisolated")
}

print(build())
print(await away { mainOnly() })
print(report())

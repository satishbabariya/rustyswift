// `@MainActor` is accepted (every task runs on the main thread); `MainActor.run` runs its body.
@MainActor
final class Screen {
    var lines: [String] = []
    func show(_ s: String) { lines.append(s) }
}

@MainActor
func render(_ screen: Screen) {
    screen.show("rendered")
}

func compute() async -> Int {
    await Task.yield()
    return 21
}

let screen = Screen()
render(copy screen)
let n = await compute()
let doubled = await MainActor.run {
    screen.show("value \(n)")
    return n * 2
}
print(doubled)
print(screen.lines)

private let limit = 10
private var count = 0
private func helper(_ n: Int) -> Int { n + limit }
private struct Box { var value: Int; var count: Int { value * 2 } }
fileprivate enum Mode { case on, off }
func a() -> String {
    count += 1
    let b = Box(value: helper(count))
    let m = Mode.on
    return "a \(limit) \(count) \(b.count) \(b) \(m)"
}

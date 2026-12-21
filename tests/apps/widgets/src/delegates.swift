final class Controller: ViewDelegate {
    let title: String
    var log: [String] = []
    var handles: Set<String>
    init(title: String, handles: Set<String>) { self.title = title; self.handles = handles }
    func viewDidLayout(_ view: View) { log.append("\(view.name)@\(view.frame)") }
    func view(_ view: View, didReceiveTap point: (Int, Int)) -> Bool {
        log.append("tap \(view.name) \(point.0),\(point.1)")
        if let b = view as? Button {
            b.taps += 1
            b.onTap?(b)
        }
        return handles.contains(view.name)
    }
    deinit { print("controller \(title) gone") }
}

final class Quiet: ViewDelegate {
    func view(_ view: View, didReceiveTap point: (Int, Int)) -> Bool { false }
}

func focusNext(_ items: [any Focusable]) {
    guard !items.isEmpty else { return }
    let i = items.firstIndex { $0.isFocused }
    if let i { items[i].isFocused = false }
    let next = i.map { ($0 + 1) % items.count } ?? 0
    items[next].isFocused = true
}

class View: CustomStringConvertible {
    let name: String
    var frame: Rect = .zero
    private(set) var children: [View] = []
    weak var parent: View?
    weak var delegate: (any ViewDelegate)?
    var isHidden = false
    var layoutCount = 0

    init(name: String) { self.name = name }

    var description: String { "\(kind)(\(name)) \(frame)" }
    var kind: String { "View" }

    func add(_ child: View) {
        child.removeFromParent()
        children.append(child)
        child.parent = self
    }

    func removeFromParent() {
        guard let p = parent else { return }
        p.children.removeAll { $0 === self }
        parent = nil
    }

    func intrinsicSize() -> (w: Int, h: Int) { (10, 2) }

    func layout(in bounds: Rect) {
        frame = bounds
        layoutCount += 1
        layoutChildren()
        delegate?.viewDidLayout(self)
    }

    func layoutChildren() {
        for c in children where !c.isHidden {
            c.layout(in: frame)
        }
    }

    func hitTest(_ x: Int, _ y: Int) -> View? {
        guard !isHidden, frame.contains(x, y) else { return nil }
        for c in children.reversed() {
            if let hit = c.hitTest(x, y) { return hit }
        }
        return self
    }

    func tap(_ x: Int, _ y: Int) -> String {
        guard let target = hitTest(x, y) else { return "miss" }
        var v: View? = target
        while let cur = v {
            if let d = cur.delegate, d.view(cur, didReceiveTap: (x, y)) {
                return "\(cur.name) handled"
            }
            v = cur.parent
        }
        return "\(target.name) unhandled"
    }

    func dump(_ indent: Int = 0) -> [String] {
        var out = [String(repeating: "  ", count: indent) + description + (isHidden ? " hidden" : "")]
        for c in children { out += c.dump(indent + 1) }
        return out
    }

    var depth: Int { parent.map { $0.depth + 1 } ?? 0 }
}

class Label: View {
    var text: String
    init(name: String, text: String) { self.text = text; super.init(name: name) }
    override var kind: String { "Label" }
    override func intrinsicSize() -> (w: Int, h: Int) { (text.count + 2, 1) }
    override var description: String { super.description + " \"\(text)\"" }
}

final class Button: Label, Focusable {
    var isFocused = false { didSet { if oldValue != isFocused { focusChanged() } } }
    var taps = 0
    var onTap: ((Button) -> Void)?
    override var kind: String { "Button" }
    override func intrinsicSize() -> (w: Int, h: Int) {
        let s = super.intrinsicSize()
        return (s.w + 2, s.h + 1)
    }
    func focusChanged() { print("  focus \(name): \(isFocused)") }
}

class Stack: View {
    enum Axis { case vertical, horizontal }
    let axis: Axis
    var spacing: Int
    init(name: String, axis: Axis, spacing: Int = 1) { self.axis = axis; self.spacing = spacing; super.init(name: name) }
    override var kind: String { axis == .vertical ? "VStack" : "HStack" }
    override func layoutChildren() {
        var cx = frame.x, cy = frame.y
        for c in children where !c.isHidden {
            let s = c.intrinsicSize()
            switch axis {
            case .vertical:
                c.layout(in: Rect(x: cx, y: cy, w: min(s.w, frame.w), h: s.h))
                cy += s.h + spacing
            case .horizontal:
                c.layout(in: Rect(x: cx, y: cy, w: s.w, h: min(s.h, frame.h)))
                cx += s.w + spacing
            }
        }
    }
    override func intrinsicSize() -> (w: Int, h: Int) {
        let sizes = children.filter { !$0.isHidden }.map { $0.intrinsicSize() }
        let gaps = max(0, sizes.count - 1) * spacing
        switch axis {
        case .vertical: return (sizes.map(\.w).max() ?? 0, sizes.map(\.h).reduce(0, +) + gaps)
        case .horizontal: return (sizes.map(\.w).reduce(0, +) + gaps, sizes.map(\.h).max() ?? 0)
        }
    }
}

final class Padding: View {
    let amount: Int
    init(name: String, amount: Int) { self.amount = amount; super.init(name: name) }
    override var kind: String { "Padding" }
    override func layoutChildren() {
        for c in children { c.layout(in: frame.inset(amount)) }
    }
    override func intrinsicSize() -> (w: Int, h: Int) {
        let s = children.first?.intrinsicSize() ?? (w: 0, h: 0)
        return (s.w + 2 * amount, s.h + 2 * amount)
    }
}

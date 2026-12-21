final class History {
    private let doc: Document
    private var undoStack: [any Command] = []
    private var redoStack: [any Command] = []
    var limit: Int
    private(set) var log: [String] = []
    init(_ doc: Document, limit: Int = 10) { self.doc = doc; self.limit = limit }

    func perform(_ c: any Command) {
        c.apply(to: doc)
        redoStack.removeAll()
        if let last = undoStack.last, let m = last.absorbing(c) {
            undoStack[undoStack.count - 1] = m
            log.append("merge \(m)")
        } else {
            undoStack.append(c)
            log.append("do \(c)")
        }
        if undoStack.count > limit { undoStack.removeFirst(undoStack.count - limit) }
    }

    @discardableResult
    func undo() -> Bool {
        guard let c = undoStack.popLast() else { return false }
        c.revert(on: doc)
        redoStack.append(c)
        log.append("undo \(c)")
        return true
    }

    @discardableResult
    func redo() -> Bool {
        guard let c = redoStack.popLast() else { return false }
        c.apply(to: doc)
        undoStack.append(c)
        log.append("redo \(c)")
        return true
    }

    func repeatLast() {
        guard let c = undoStack.last else { return }
        perform(duplicate(c))
    }

    var canUndo: Bool { !undoStack.isEmpty }
    var canRedo: Bool { !redoStack.isEmpty }
    var depth: (undo: Int, redo: Int) { (undoStack.count, redoStack.count) }
}

func duplicate<C: Command>(_ c: C) -> C { c.copy() }

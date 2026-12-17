// error: write the type of 'tag' (`var tag: T = …`): a subclass overrides it, and rustyswift needs its type
// error: overriding a `weak` or `unowned` property ('owner') is not supported in rustyswift yet
// not-error: __stored_
func makeTag() -> String { "t" }

class Node {
    var tag = makeTag()
    weak var owner: Node?
    init() {}
}

class Leaf: Node {
    override var tag: String {
        didSet { print(tag) }
    }
    override var owner: Node? {
        didSet { print("owner") }
    }
}

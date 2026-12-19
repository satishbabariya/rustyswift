// Nested result builders: a builder closure inside another one, with the same builder and with
// a different one, inside a non-builder closure, and a builder closure as the value of a `let`
// in a builder body.

@resultBuilder
enum TreeBuilder {
    static func buildBlock(_ parts: [Tree]...) -> [Tree] { parts.flatMap { $0 } }
    static func buildExpression(_ t: Tree) -> [Tree] { [t] }
    static func buildExpression(_ ts: [Tree]) -> [Tree] { ts }
    static func buildOptional(_ c: [Tree]?) -> [Tree] { c ?? [] }
    static func buildArray(_ c: [[Tree]]) -> [Tree] { c.flatMap { $0 } }
}

@resultBuilder
enum WordsBuilder {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}

struct Tree {
    var name: String
    var tags: [String]
    var children: [Tree]

    init(_ name: String, tags: [String] = [], @TreeBuilder children: () -> [Tree] = { [] }) {
        self.name = name
        self.tags = tags
        self.children = children()
    }

    func show(_ indent: String = "") {
        let t = tags.isEmpty ? "" : " [" + tags.joined(separator: ", ") + "]"
        print(indent + name + t)
        for c in children {
            c.show(indent + "  ")
        }
    }
}

func words(@WordsBuilder _ make: () -> [String]) -> [String] { make() }

func forest(@TreeBuilder _ make: () -> [Tree]) -> [Tree] { make() }

let depth = 2
let trees = forest {
    Tree("root") {
        Tree("leaf")
        Tree("branch", tags: words {
            "green"
            "tall"
        }) {
            for i in 1...depth {
                Tree("twig \(i)")
            }
        }
        if depth > 1 {
            Tree("deep") {
                Tree("deeper") {
                    Tree("deepest")
                }
            }
        }
    }
    ["x", "y"].map { n in
        Tree(n) {
            Tree(n + "'")
        }
    }
    let extra = forest {
        Tree("extra")
    }
    extra
}
for t in trees {
    t.show()
}

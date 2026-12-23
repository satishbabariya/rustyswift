// Result builders (SE-0289): an HTML-like DSL. A closure passed for a parameter marked with the
// builder, a trailing closure too, and a function, a computed property and a protocol
// requirement's implementation marked with it become calls of the builder's static methods.

indirect enum Node {
    case text(String)
    case element(String, [Node])
}

func render(_ n: Node) -> String {
    switch n {
    case .text(let s):
        return s
    case .element(let tag, let children):
        var out = "<" + tag + ">"
        for c in children {
            out += render(c)
        }
        return out + "</" + tag + ">"
    }
}

@resultBuilder
enum HTMLBuilder {
    static func buildBlock(_ parts: [Node]...) -> [Node] { parts.flatMap { $0 } }
    static func buildExpression(_ n: Node) -> [Node] { [n] }
    static func buildExpression(_ s: String) -> [Node] { [.text(s)] }
    static func buildOptional(_ c: [Node]?) -> [Node] { c ?? [] }
    static func buildEither(first c: [Node]) -> [Node] { c }
    static func buildEither(second c: [Node]) -> [Node] { c }
    static func buildArray(_ c: [[Node]]) -> [Node] { c.flatMap { $0 } }
}

func element(_ tag: String, @HTMLBuilder _ content: () -> [Node]) -> Node {
    .element(tag, content())
}
func div(@HTMLBuilder content: () -> [Node]) -> Node { element("div", content) }
func ul(@HTMLBuilder _ content: () -> [Node]) -> Node { element("ul", content) }
func li(_ text: String) -> Node { element("li") { text } }

struct User {
    var name: String
    var admin: Bool
    var tags: [String]
}

func page(for user: User) -> Node {
    div {
        element("h1") { "Hello, " + user.name }
        if user.admin {
            element("b") { "admin" }
        }
        if user.tags.isEmpty {
            "no tags"
        } else if user.tags.count == 1 {
            "one tag:"
            user.tags[0]
        } else {
            let count = user.tags.count
            "\(count) tags"
            ul {
                for t in user.tags {
                    li(t)
                }
            }
        }
        switch user.name.count {
        case 0:
            "anonymous"
        case 1...3:
            element("i") { "short name" }
        default:
            element("i") { "long name" }
        }
    }
}

print(render(page(for: User(name: "Ann", admin: true, tags: []))))
print(render(page(for: User(name: "Robert", admin: false, tags: ["x"]))))
print(render(page(for: User(name: "", admin: false, tags: ["a", "b", "c"]))))

// a function body and a computed property marked with the builder
@HTMLBuilder
func footer(_ year: Int) -> [Node] {
    "(c) "
    "\(year)"
    if year > 2000 {
        element("small") { "this century" }
    }
}
print(footer(2024).map(render).joined())

struct Card {
    var title: String
    var lines: [String]

    @HTMLBuilder var body: [Node] {
        element("h2") { title }
        for (i, l) in lines.enumerated() {
            element("p") {
                "\(i + 1). "
                l
            }
        }
    }
}
print(Card(title: "Notes", lines: ["one", "two"]).body.map(render).joined())

// a protocol requirement marked with the builder: its implementations get it too
protocol Component {
    @HTMLBuilder var content: [Node] { get }
}

struct Badge: Component {
    var label: String
    var count: Int
    var content: [Node] {
        element("span") { label }
        if count > 0 {
            element("sup") { "\(count)" }
        }
    }
}
print(Badge(label: "inbox", count: 3).content.map(render).joined())
print(Badge(label: "spam", count: 0).content.map(render).joined())

// an initializer's builder parameter, and a method's (as trailing closures)
struct Document {
    var nodes: [Node]
    init(@HTMLBuilder _ build: () -> [Node]) {
        nodes = build()
    }
    func appending(@HTMLBuilder _ more: () -> [Node]) -> Document {
        var d = self
        d.nodes += more()
        return d
    }
    func html() -> String {
        nodes.map(render).joined(separator: "\n")
    }
}

let doc = Document {
    element("header") { "Top" }
    div {
        "body"
    }
}.appending {
    element("footer") { "Bottom" }
}
print(doc.html())

// a builder closure with a parameter
func repeated(_ n: Int, @HTMLBuilder _ row: (Int) -> [Node]) -> [Node] {
    var out: [Node] = []
    for i in 0..<n {
        out += row(i)
    }
    return out
}
print(repeated(3) { i in
    element("td") { "\(i)" }
    if i % 2 == 0 {
        "even"
    }
}.map(render).joined())

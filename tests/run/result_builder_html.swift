// An HTML-like DSL with a result builder: elements with attributes, text that is escaped,
// components that implement a protocol requirement marked with the builder, and a generic
// list whose row closure is a builder closure with a parameter.

struct Element {
    var tag: String
    var attributes: [(String, String)] = []
    var children: [HTML] = []

    func attr(_ name: String, _ value: String) -> Element {
        var e = self
        e.attributes.append((name, value))
        return e
    }
}

enum HTML {
    case text(String)
    case element(Element)

    var rendered: String {
        switch self {
        case .text(let s):
            var out = ""
            for c in s {
                switch c {
                case "<": out += "&lt;"
                case ">": out += "&gt;"
                case "&": out += "&amp;"
                default: out.append(c)
                }
            }
            return out
        case .element(let e):
            var open = "<" + e.tag
            for (k, v) in e.attributes {
                open += " \(k)=\"\(v)\""
            }
            return open + ">" + e.children.map { $0.rendered }.joined() + "</" + e.tag + ">"
        }
    }
}

@resultBuilder
struct HTMLBuilder {
    static func buildBlock(_ parts: [HTML]...) -> [HTML] { parts.flatMap { $0 } }
    static func buildExpression(_ s: String) -> [HTML] { [.text(s)] }
    static func buildExpression(_ e: Element) -> [HTML] { [.element(e)] }
    static func buildExpression(_ hs: [HTML]) -> [HTML] { hs }
    static func buildOptional(_ c: [HTML]?) -> [HTML] { c ?? [] }
    static func buildEither(first c: [HTML]) -> [HTML] { c }
    static func buildEither(second c: [HTML]) -> [HTML] { c }
    static func buildArray(_ c: [[HTML]]) -> [HTML] { c.flatMap { $0 } }
    static func buildFinalResult(_ c: [HTML]) -> [HTML] { c }
}

func tag(_ name: String, @HTMLBuilder _ content: () -> [HTML] = { [] }) -> Element {
    Element(tag: name, children: content())
}

protocol Component {
    @HTMLBuilder var body: [HTML] { get }
}

struct Link: Component {
    var url: String
    var label: String
    var body: [HTML] {
        tag("a") { label }.attr("href", url)
    }
}

struct ItemList<Item> {
    var items: [Item]
    var row: (Item) -> [HTML]
    init(_ items: [Item], @HTMLBuilder row: @escaping (Item) -> [HTML]) {
        self.items = items
        self.row = row
    }
    @HTMLBuilder var body: [HTML] {
        tag("ul") {
            for i in items {
                let r: [HTML] = row(i)
                tag("li") { r }
            }
        }
    }
}

struct Product {
    var name: String
    var price: Int
    var onSale: Bool
}

let products = [Product(name: "Tea & Cake", price: 4, onSale: true), Product(name: "<Coffee>", price: 3, onSale: false)]

let page = tag("html") {
    tag("head") { tag("title") { "Shop" } }
    tag("body") {
        tag("h1") { "Products" }.attr("class", "big")
        ItemList(products) { (p: Product) in
            p.name
            " $\(p.price)"
            if p.onSale {
                tag("em") { " sale" }
            }
        }.body
        Link(url: "/cart", label: "Cart").body
        if products.isEmpty {
            "nothing to sell"
        } else {
            tag("p") { "\(products.count) products" }
        }
    }.attr("id", "main")
}
print(HTML.element(page).rendered)

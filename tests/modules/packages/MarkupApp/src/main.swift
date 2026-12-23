import Markup

@MarkupBuilder
func letter(to name: String, items: [String]) -> [Markup] {
    node("p") { "Dear " + name }
    if !items.isEmpty {
        node("ul") {
            for i in items {
                node("li") { i }
            }
        }
    }
    signature("me")
}

print(letter(to: "Ann", items: ["tea", "cake"]).map { $0.render() }.joined())
print(node("div") {
    if Bool.random() || true {
        "yes"
    } else {
        "no"
    }
}.render())

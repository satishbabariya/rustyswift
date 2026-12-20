import Builders

class Page: Builder {
    var title = ""
    func titled(_ t: String) -> Self {
        title = t
        return self
    }
}

let p: Page = Page.start().tag("a").titled("Home").tag("b")
print(p.title, p.tags, p.ifTagged()?.title ?? "none", Page.start().ifTagged()?.title ?? "none")
print(p.checked().titled("About").title, type(of: p.checked()))

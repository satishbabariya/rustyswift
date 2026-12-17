import Copiers

final class Note: Memo {
    override func copy() -> Note { Note(title: title + "!") }
    override func kind() -> String { "note" }
    func pin() -> String { "pinned " + title }
}

// a client's overrides of a library's `open` `async` method, in a hierarchy of its own
class Letter: Memo {
    override func render() async -> String { "letter " + (await super.render()) }
}

final class Postcard: Letter {
    override func render() async -> String { "postcard(" + (await super.render()) + ")" }
}

final class Envelope: Letter {}

let m: Memo = Memo(title: "m").copy()
print(m.title, m.kind())
print(Memo(title: "x").draft().title)
let n: Note = Note(title: "n").copy()
print(n.pin())
let asMemo: Memo = Note(title: "k")
print(asMemo.copy().kind(), asMemo.draft().kind())
let docs: [Doc] = [Doc(title: "a"), Memo(title: "b"), Note(title: "c"), Letter(title: "d"), Postcard(title: "e"), Envelope(title: "f")]
for line in copies(copy docs) {
    print(line)
}
for d in borrow docs {
    print(d.draft()?.title ?? "no draft")
}

// generic and `async` methods of the library's classes, on a client's subclass too
func renderAll(_ docs: [Doc]) async {
    for d in borrow docs {
        print(d.stamp(7), d.stamp("x"), await d.render())
    }
}

await renderAll(copy docs)

let letter: Letter = Postcard(title: "p")
print(await letter.render())
print(await rendered(docs))
print(await renderOne(Postcard(title: "q")), await renderOne(Memo(title: "r")))
let asDoc: Doc = Envelope(title: "s")
print(await renderOne(asDoc))

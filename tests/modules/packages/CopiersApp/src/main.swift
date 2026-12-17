import Copiers

final class Note: Memo {
    override func copy() -> Note { Note(title: title + "!") }
    override func kind() -> String { "note" }
    func pin() -> String { "pinned " + title }
}

let m: Memo = Memo(title: "m").copy()
print(m.title, m.kind())
print(Memo(title: "x").draft().title)
let n: Note = Note(title: "n").copy()
print(n.pin())
let asMemo: Memo = Note(title: "k")
print(asMemo.copy().kind(), asMemo.draft().kind())
let docs: [Doc] = [Doc(title: "a"), Memo(title: "b"), Note(title: "c")]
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

await renderAll(docs)

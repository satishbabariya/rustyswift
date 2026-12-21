// An undo/redo stack: class-constrained commands with Self requirements, generic key-path commands, merging and groups.

let doc = Document()
let h = History(doc, limit: 5)
h.perform(SetValue("title", \Document.title, "Notes"))
h.perform(InsertLine("first"))
h.perform(InsertLine("second"))
h.perform(SetValue("zoom", \Document.zoom, 120))
h.perform(SetValue("zoom", \Document.zoom, 150))
print(doc, h.depth)
h.undo()
print(doc, h.depth)
h.redo()
h.perform(Group("header", [InsertLine("# Title", at: 0), SetValue("title", \Document.title, "Doc")]))
print(doc)
h.undo(); h.undo()
print(doc, h.canUndo, h.canRedo)
h.redo()
h.repeatLast()
print(doc, h.depth)
var n = 0
while h.undo() { n += 1 }
print("undid", n, doc)
while h.redo() {}
print(doc)
h.perform(InsertLine("x"))
print(h.redo(), h.depth)
for e in h.log { print(" ", e) }
let cmds: [any Command] = [InsertLine("a"), SetValue("zoom", \Document.zoom, 1), Group("g", [])]
print(cmds.map { $0 is InsertLine }, cmds.compactMap { $0 as? Group }.map(\.name), cmds.map(\.description))

// A widget tree: views with a weak delegate, layout passes, overrides, hit testing and focus.

let root = Padding(name: "root", amount: 1)
let column = Stack(name: "column", axis: .vertical)
let title = Label(name: "title", text: "Settings")
let row = Stack(name: "row", axis: .horizontal, spacing: 2)
let ok = Button(name: "ok", text: "OK")
let cancel = Button(name: "cancel", text: "Cancel")
root.add(column)
column.add(title)
column.add(row)
row.add(ok)
row.add(cancel)

var tapped: [String] = []
ok.onTap = { b in tapped.append("\(b.text)#\(b.taps)") }
cancel.onTap = { [weak column] b in
    tapped.append("cancel in \(column?.name ?? "?")")
}

var controller: Controller? = Controller(title: "main", handles: ["ok", "row"])
ok.delegate = controller
row.delegate = controller
cancel.delegate = Quiet()
print("quiet delegate kept:", cancel.delegate == nil ? "no" : "yes")

let size = root.intrinsicSize()
print("intrinsic", size.w, size.h)
root.layout(in: Rect(x: 0, y: 0, w: 40, h: 12))
for line in root.dump() { print(line) }
print("layouts:", [root, column, title, row, ok, cancel].map(\.layoutCount))
print("depths:", [root, column, row, ok].map(\.depth))

for (x, y) in [(2, 3), (12, 4), (2, 1), (16, 3), (39, 11), (60, 1)] {
    print("tap (\(x),\(y)) ->", root.tap(x, y))
}
print("taps:", ok.taps, cancel.taps, tapped)
print(controller?.log.joined(separator: "; ") ?? "")

let focusables: [any Focusable] = [ok, cancel]
focusNext(focusables)
focusNext(focusables)
focusNext(focusables)
print("focused:", focusables.map { ($0 as? View)?.name ?? "?" }.filter { _ in true }, focusables.map(\.isFocused))

cancel.isHidden = true
root.layout(in: Rect(x: 0, y: 0, w: 40, h: 12))
print(row.intrinsicSize().w, ok.frame)
row.removeFromParent()
print(column.children.map(\.name), row.parent == nil, ok.parent === row)
let views: [View] = [root, column, title, row, ok, cancel]
let labels = views.compactMap { $0 as? Label }
print(labels.map(\.text), views.filter { $0 is Stack }.count, views.contains { $0 is Padding })
controller = nil
print("delegate after release:", ok.delegate == nil, row.delegate == nil)

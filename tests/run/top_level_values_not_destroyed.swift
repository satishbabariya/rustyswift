// The values top-level code makes are globals in Swift, never destroyed: no `deinit` runs for
// them when the program ends (one replaced or released earlier is destroyed then)
final class Tracked {
    let name: String
    init(_ n: String) { name = n }
    deinit { print("deinit", name) }
}
let kept = Tracked("kept")
var replaced: Tracked? = Tracked("first")
replaced = Tracked("second")
do {
    let scoped = Tracked("scoped")
    print("in scope", scoped.name)
}
var list = [Tracked("x"), Tracked("y")]
list.removeFirst()
print("end", kept.name, replaced?.name ?? "-", list.map(\.name))
print("no newline at the end", terminator: "")

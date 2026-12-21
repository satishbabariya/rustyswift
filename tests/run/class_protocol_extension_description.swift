// `description` of a class-constrained protocol's existential, when the protocol refines
// `CustomStringConvertible` and its extension implements it (one member, not two)
protocol Command: AnyObject, CustomStringConvertible {
    var name: String { get }
}
extension Command { var description: String { name } }
final class Insert: Command { let name = "insert" }
final class Group: Command {
    let name = "group"
    var parts: [any Command] = [Insert(), Insert()]
    var description: String { "\(name){\(parts.map(\.description).joined(separator: ","))}" }
}
let cmds: [any Command] = [Insert(), Group()]
print(cmds.map(\.description), cmds.map { $0.description }, cmds[0].description, "\(cmds[1])")
let bare: [Command] = [Group()]
print(bare[0].description, bare.map(\.description))

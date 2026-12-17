// A method or property declared only in a protocol extension is dispatched statically (#104):
// through `any P` or a generic `T: P` the extension's version runs; on the concrete type, the
// type's own member. Requirements with defaults stay dynamic.
protocol Greeter {
    func greet() -> String
}
extension Greeter {
    func greet() -> String { "hello" }
    func farewell() -> String { "bye (extension)" }
    var mood: String { "neutral" }
    func both() -> String { "\(greet()) / \(farewell())" }
}
struct Pirate: Greeter {
    func greet() -> String { "ahoy" }
    func farewell() -> String { "arr (type)" }
    var mood: String { "salty" }
}
struct Plain: Greeter {}

func leave<G: Greeter>(_ g: G) -> String { g.farewell() }
func moodOf<G: Greeter>(_ g: G) -> String { g.mood }
let g: any Greeter = Pirate()
print(g.greet(), "|", g.farewell(), "|", leave(Pirate()), "|", Pirate().farewell())
print(g.mood, moodOf(Pirate()), Pirate().mood)
print(Pirate().both())
print(Plain().greet(), Plain().farewell(), leave(Plain()))

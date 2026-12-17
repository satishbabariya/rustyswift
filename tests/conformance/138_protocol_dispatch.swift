// Protocol dispatch: requirements with default implementations are dispatched dynamically
// (a conforming type's override wins, even through `any P` or a generic), while methods that
// exist only in a protocol extension are dispatched statically.
protocol Greeter {
    var name: String { get }
    func greet() -> String
}

extension Greeter {
    func greet() -> String { "Hello, \(name)" }
    func shout() -> String { greet().uppercased() + "!" }
    func farewell() -> String { "Bye from \(name)" }
}

struct English: Greeter {
    let name: String
}

struct Pirate: Greeter {
    let name: String
    func greet() -> String { "Ahoy, \(name)" }
    func farewell() -> String { "Arr, \(name) be off" }
}

func welcome<G: Greeter>(_ g: G) -> String { g.greet() }
func leave<G: Greeter>(_ g: G) -> String { g.farewell() }

let crowd: [any Greeter] = [English(name: "Ann"), Pirate(name: "Bo")]
for g in crowd {
    print(g.greet(), "/", g.shout(), "/", g.farewell())
}
print(welcome(Pirate(name: "Cy")), "|", welcome(English(name: "Di")))
let p = Pirate(name: "Ed")
print(p.farewell(), "|", leave(p))

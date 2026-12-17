// Value semantics with explicit copies: structs holding arrays and nested structs copied with
// `copy`, then diverging; a copied array of structs; a struct in a dictionary copied out.
// Ownership: Swift copies on assignment; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
struct Stats {
    var count = 0
    var samples: [Int] = []

    mutating func add(_ x: Int) {
        count += 1
        samples.append(x)
    }
}

struct Player {
    var name: String
    var stats = Stats()
    var inventory: [String] = []
}

var p1 = Player(name: "ann")
p1.stats.add(10)
p1.inventory.append("sword")
var p2 = copy p1
p2.name = "bob"
p2.stats.add(20)
p2.inventory[0] = "axe"
p2.inventory.append("shield")
print(p1.name, p1.stats.count, p1.stats.samples, p1.inventory)
print(p2.name, p2.stats.count, p2.stats.samples, p2.inventory)

var team = [copy p1, copy p2]
var snapshot = copy team
team[0].stats.add(99)
team[1].name += "!"
snapshot.append(Player(name: "cy"))
print(team.map { "\($0.name):\($0.stats.count)" }, snapshot.map { "\($0.name):\($0.stats.count)" })

var registry: [String: Player] = ["ann": copy p1]
var fromRegistry = registry["ann"]!
fromRegistry.stats.add(1)
print(registry["ann"]!.stats.count, fromRegistry.stats.count)
registry["ann"]!.stats.add(2)
registry["ann"]?.inventory.removeAll()
print(registry["ann"]!.stats.samples, registry["ann"]!.inventory, p1.inventory)

func bumped(_ s: Stats) -> Stats {
    var t = s
    t.add(t.count * 100)
    return t
}
let base = Stats(count: 1, samples: [5])
let next = bumped(copy base)
print(base.samples, next.samples, next.count)

var registry = Registry()
for t: any Plugin.Type in [Upper.self, Reverse.self, Counter.self] {
    registry.register(t)
}
print("known:", registry.known.joined(separator: ", "))
print(registry.activate("upper"), registry.activate("nope"), registry.activate("reverse"))

var counter = Counter.make()
counter.set("unit", "letters")
counter.set("priority", "9")
registry.add(counter)

for line in ["!hello", "~stressed", "#four", "plain"] {
    print(registry.run(line))
}
print(describeAll(registry.active))
print(registry.active.map { $0.priority })
print(registry.active.map { $0.banner() }.joined())

// Same-type merging through `Self`
var a = Counter(), b = Counter()
a.seen = 2
b.seen = 3
b.set("unit", "u")
let m = combine(a, b)
print(m.seen, m.option("unit"), combine(Upper(), Upper()).describe())

// Recovering concrete types from existentials
print(registry.plugins(of: Counter.self).map { $0.option("unit") })
print(registry.plugins(of: Upper.self).count, registry.plugins(of: Reverse.self).count)
let fresh = makeAll([Reverse.self, Upper.self])
print(describeAll(fresh), fresh.compactMap { $0.handle("~ab") })
let ids = fresh.map { type(of: $0).id }
print(ids)

// error: actor-isolated property 'value' can not be mutated from a nonisolated context
actor Counter {
    var value = 0
}
let c = Counter()
c.value = 3
print(await c.value)

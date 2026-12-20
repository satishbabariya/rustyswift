// A generic recursive nested function, called from an escaping closure, sharing a variable
// and borrowing a parameter the closure copies; and one in an async function.

final class Hub {
    var handlers: [() -> Void] = []
    func on(_ f: @escaping () -> Void) { handlers.append(f) }
    func fire() { for h in handlers { h() } }
}

func collect<T: Comparable>(_ xs: [T], _ hub: Hub) -> () -> [T] {
    var out: [T] = []
    func take(_ i: Int) {
        if i >= xs.count { return }
        out.append(xs[i])
        take(i + 2)
    }
    hub.on { take(0) }
    take(1)
    return { out.sorted() }
}

func tick() async -> Int { 3 }

func asyncWalk(_ hub: Hub) async -> Int {
    var sum = 0
    func add(_ n: Int) { if n > 0 { sum += n; add(n - 1) } }
    hub.on { add(2) }
    add(await tick())
    hub.fire()
    return sum
}

let hub = Hub()
let r = collect([5, 3, 9, 1, 7], hub)
hub.fire()
print(r())
print(await asyncWalk(Hub()))

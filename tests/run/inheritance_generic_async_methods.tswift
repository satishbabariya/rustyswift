// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Generic and `async` methods of classes in a hierarchy, dispatched on the object's class (#346).
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func describe<T: CustomStringConvertible>(_ x: T) -> String { name + " sees " + x.description }
    func pair<A, B>(_ a: A, _ b: B) -> (A, B) { (a, b) }
    func kind() -> String { "animal" }
}

class Dog: Animal {
    override func describe<T: CustomStringConvertible>(_ x: T) -> String {
        "dog " + super.describe(x)
    }
    override func kind() -> String { "dog" }
}

final class Puppy: Dog {
    override func describe<T: CustomStringConvertible>(_ x: T) -> String {
        "puppy(" + super.describe(x) + ")"
    }
}

final class Cat: Animal {}

func show<A: Animal>(_ a: A) -> String { a.describe(42) }

let zoo: [Animal] = [Animal(name: "a"), Dog(name: "d"), Puppy(name: "p"), Cat(name: "c")]
for z in borrow zoo {
    print(z.describe(1), z.describe("s"), z.pair(1, "x").1)
}
let p = Puppy(name: "q")
print(p.describe(2.5))
print(show(Dog(name: "e")))

class Counter {
    var n = 0
    func apply<T>(_ f: (Int) -> T) -> T { f(n) }
    func bump() -> Int {
        n += 1
        return apply { $0 * 10 }
    }
}

class Doubler: Counter {
    override func apply<T>(_ f: (Int) -> T) -> T { f(n * 2) }
}

let cs: [Counter] = [Counter(), Doubler()]
for c in borrow cs {
    print(c.bump(), c.apply { "v\($0)" })
}

class Loader {
    let id: Int
    init(id: Int) { self.id = id }
    func load() async -> String { "loader \(id)" }
    func loadTwice() async -> String {
        let a = await load()
        let b = await load()
        return a + "+" + b
    }
    func fetch(_ n: Int) async throws -> Int {
        if n < 0 { throw LoadError.bad }
        return n * id
    }
}

enum LoadError: Error { case bad }

class CachedLoader: Loader {
    override func load() async -> String { "cached(" + (await super.load()) + ")" }
}

final class FastLoader: CachedLoader {
    override func load() async -> String { "fast" }
    override func fetch(_ n: Int) async throws -> Int { n }
}

func run() async {
    let ls: [Loader] = [Loader(id: 1), CachedLoader(id: 2), FastLoader(id: 3)]
    for l in borrow ls {
        print(await l.load(), await l.loadTwice())
        do {
            print(try await l.fetch(5))
            print(try await l.fetch(-1))
        } catch {
            print("error", error)
        }
    }
}


await run()

// A 4-level chain where levels 2 and 4 override, and a branch whose override is deeper than its
// sibling's: each object gets the nearest override in its own chain, as Swift dispatches.
class L1 {
    func tag<T>(_ x: T) -> String { "L1" }
    func wait() async -> String { "L1" }
}

class L2: L1 {
    override func tag<T>(_ x: T) -> String { "L2>" + super.tag(x) }
    override func wait() async -> String { "L2>" + (await super.wait()) }
}

class L3: L2 {}

class L4: L3 {
    override func tag<T>(_ x: T) -> String { "L4>" + super.tag(x) }
    override func wait() async -> String { "L4>" + (await super.wait()) }
}

class B2: L1 {}

final class B3: B2 {
    override func tag<T>(_ x: T) -> String { "B3>" + super.tag(x) }
    override func wait() async -> String { "B3" }
}

func levels() async {
    let ls: [L1] = [L1(), L2(), L3(), L4(), B2(), B3()]
    for l in borrow ls {
        print(l.tag(0), await l.wait())
    }
    let l3: L3 = L4()
    print(l3.tag("s"))
}

await levels()

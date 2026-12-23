// Overriding `async` `class func`s (#553): each is a slot of the metatype returning a boxed future.
class Shape {
    class func load() async -> String { "shape" }
    class func both() async -> String { await Self.load() + "/" + Self.name() }
    class func name() -> String { "s" }
    class func run(_ n: Int) async { print("run", n, await load()) }
}
class Tri: Shape {
    override class func load() async -> String { "tri " + (await super.load()) }
    override class func run(_ n: Int) async { print("tri run"); await super.run(n + 1) }
}
final class Right: Tri {
    override class func load() async -> String { "right " + (await super.load()) }
}
let ts: [Shape.Type] = [Shape.self, Tri.self, Right.self]
for t in ts {
    print(await t.load(), await t.both())
    await t.run(1)
}
print(await Right.load(), await Tri.both())
let o: Shape = Right()
print(await type(of: o).load())

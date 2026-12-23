// Stored and returned async closures: an async function type outside a parameter list is an
// `Rc` of a closure returning a boxed future (`ts_shared_async_fn<N>`), called with `await`.
func double(_ x: Int) async -> Int {
    await Task.yield()
    return x * 2
}

enum JobError: Error { case failed(String) }

// local constants, annotated and inferred (`{ await … }` is an async closure)
let base = 10
let addBase: (Int) async -> Int = { x in await double(x) + base }
let inferred = { await double(base) }
let typed = { (x: Int) async -> Int in x + 1 }
print(await addBase(1), await inferred(), await typed(41))

// a throwing one, through a typealias
typealias Step = (Int) async throws -> Int
let check: Step = { x in
    if x < 0 { throw JobError.failed("negative \(x)") }
    return x
}
print(try await check(3))
do {
    _ = try await check(-1)
} catch {
    print("caught \(error)")
}

// returned from a function, generic or not
func adder(_ k: Int) -> (Int) async -> Int {
    { x in await double(x) + k }
}
func constant<T>(_ v: T) -> () async -> T {
    return { v }
}
let add3 = adder(3)
print(await add3(5), await adder(1)(1), await constant("hi")())

// a returned closure keeps its own state
func makeCounter() -> () async -> Int {
    var n = 0
    return {
        n += 1
        await Task.yield()
        return n
    }
}
let next = makeCounter()
print(await next(), await next(), await next())

// arrays and dictionaries of async closures
var stages: [(Int) async -> Int] = [{ $0 + 1 }, { await double($0) }]
stages.append(add3)
var v = 1
for stage in stages {
    v = await stage(v)
}
print(v, await stages[1](10))
let named: [String: () async -> String] = ["a": { "alpha" }, "b": { "beta" }]
for key in named.keys.sorted() {
    if let f = named[key] {
        print(key, await f())
    }
}

// properties: a struct's `let`, a class's `var` set later, an optional handler
struct Job {
    let name: String
    let run: () async throws -> String
}
let jobs = [
    Job(name: "ok", run: { "done" }),
    Job(name: "bad", run: { throw JobError.failed("bad") }),
]
for job in jobs {
    do {
        print(job.name, try await job.run())
    } catch {
        print(job.name, "failed: \(error)")
    }
}

final class Worker {
    var transform: (Int) async -> Int
    var onDone: ((Int) async -> Void)?
    init(transform: @escaping (Int) async -> Int) {
        self.transform = transform
    }
    func work(_ x: Int) async -> Int {
        let r = await transform(x)
        await onDone?(r)
        return r
    }
}
let w = Worker(transform: { await double($0) })
print(await w.work(4))
w.transform = { $0 - 1 }
w.onDone = { r in print("done with \(r)") }
print(await w.work(4))

// an escaping async parameter stored for later, and a stored closure passed as an argument
struct Pipeline {
    var steps: [(Int) async -> Int] = []
    mutating func add(_ step: @escaping (Int) async -> Int) {
        steps.append(step)
    }
    func run(_ x: Int) async -> Int {
        var v = x
        for s in steps {
            v = await s(v)
        }
        return v
    }
}
var p = Pipeline()
p.add { $0 * 10 }
p.add(addBase)
print(await p.run(2))

func twice(_ op: () async -> Int) async -> Int {
    await op() + op()
}
func later(_ op: @escaping () async -> Int) async -> Int {
    let t = Task { await op() }
    return await t.value
}
print(await twice(inferred), await later(inferred))

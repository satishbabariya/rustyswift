// Recursive async functions: direct, mutual, through methods, extensions, protocol extensions,
// overrides and nested functions. Swift allows them; each awaited call in a cycle is boxed.

func fib(_ n: Int) async -> Int {
    if n < 2 { return n }
    return await fib(n - 1) + fib(n - 2)
}

func isEven(_ n: Int) async -> Bool {
    if n == 0 { return true }
    return await isOdd(n - 1)
}

func isOdd(_ n: Int) async -> Bool {
    if n == 0 { return false }
    return await isEven(n - 1)
}

enum DepthError: Error { case tooDeep(Int) }

func countdown(_ n: Int, limit: Int) async throws -> [Int] {
    if n > limit { throw DepthError.tooDeep(n) }
    if n == 0 { return [0] }
    return try await [n] + countdown(n - 1, limit: limit)
}

struct Node {
    var value: Int
    var children: [Node]
}

extension Node {
    func total() async -> Int {
        var sum = value
        for child in children {
            sum += await child.total()
        }
        return sum
    }

    static func depth(_ node: Node) async -> Int {
        var deepest = 0
        for child in node.children {
            deepest = max(deepest, await Node.depth(child))
        }
        return deepest + 1
    }
}

protocol Stepper {
    func steps(_ n: Int) async -> Int
}

extension Stepper {
    func steps(_ n: Int) async -> Int {
        n == 0 ? 0 : await steps(n - 1) + 1
    }
}

struct Walker: Stepper {}

class Animal {
    func legs(_ n: Int) async -> Int {
        n <= 0 ? 0 : await legs(n - 1) + 4
    }
}

class Bird: Animal {
    override func legs(_ n: Int) async -> Int {
        n <= 0 ? 0 : await super.legs(n - 1) + 2
    }
}

struct Parser {
    let tokens: [String]

    func expr(_ i: Int) async -> (Int, Int) {
        var (value, next) = await term(i)
        while next < tokens.count && tokens[next] == "+" {
            let (rhs, after) = await term(next + 1)
            value += rhs
            next = after
        }
        return (value, next)
    }

    func term(_ i: Int) async -> (Int, Int) {
        if tokens[i] == "(" {
            let (value, next) = await expr(i + 1)
            return (value, next + 1)
        }
        return (Int(tokens[i]) ?? 0, i + 1)
    }
}

func sumAll<T: Numeric>(_ xs: [T]) async -> T {
    if xs.isEmpty { return 0 }
    return xs[0] + (await sumAll(Array(xs.dropFirst())))
}

func pairs(_ n: Int) async -> Int {
    if n <= 1 { return 1 }
    async let a = pairs(n - 1)
    async let b = pairs(n - 2)
    return await a + b
}

func leaves(_ n: Int) async -> Int {
    if n == 0 { return 1 }
    return await withTaskGroup(of: Int.self) { group in
        group.addTask { await leaves(n - 1) }
        group.addTask { await leaves(n - 1) }
        var count = 0
        for await c in group { count += c }
        return count
    }
}

func visit(_ n: Int) async -> [Int] {
    var seen: [Int] = []
    func go(_ k: Int) async {
        seen.append(k)
        if k > 0 {
            await Task.yield()
            await go(k - 1)
            await go(k - 2)
        }
    }
    await go(n)
    return seen
}

func triangle(_ n: Int) async -> Int {
    func step(_ k: Int) async -> Int { k == 0 ? 0 : await step(k - 1) + k }
    return await step(n)
}

print(await fib(15))
print(await isEven(10), await isOdd(7))
print(try await countdown(3, limit: 5))
do {
    _ = try await countdown(9, limit: 5)
} catch {
    print("error:", error)
}
let tree = Node(value: 1, children: [Node(value: 2, children: []), Node(value: 3, children: [Node(value: 4, children: [])])])
print(await tree.total(), await Node.depth(tree))
print(await Walker().steps(6))
let animal: Animal = Bird()
print(await animal.legs(3), await Animal().legs(3))
let parser = Parser(tokens: ["1", "+", "(", "2", "+", "3", ")", "+", "4"])
print(await parser.expr(0).0)
print(await sumAll([1, 2, 3, 4]), await sumAll([0.5, 0.25]))
print(await pairs(10), await leaves(4))
print(await visit(3))
print(await triangle(10))

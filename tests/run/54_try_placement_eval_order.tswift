// #146: `try` covers a whole expression, also with implicit-self methods
enum E: Error { case bad(Int) }
struct Calc {
    var calls = 0
    func eval(_ x: Int) throws -> Int {
        if x < 0 { throw E.bad(x) }
        return x
    }
    func run() throws -> Int {
        let a = try -eval(3)
        var n = 0
        while try eval(n) < 2 { n += 1 }
        if try eval(5) == 5 { n += 10 }
        let b = try eval(2) * eval(4) + 1
        return a + n + b
    }
    func failing() throws -> Int {
        return try eval(1) + eval(-7)
    }
}
let c = Calc()
print(try c.run())
do {
    _ = try c.failing()
} catch E.bad(let v) {
    print("bad", v)
}

// #147: the right side is evaluated before the write access to `self` begins
struct VM {
    var stack: [Int] = [1, 2, 3, 4]
    var memory: [Int] = [0, 0]
    var out: [Int] = []
    var top = 0
    mutating func pop() -> Int { stack.removeLast() }
    mutating func step() {
        memory[0] = pop()
        out.append(pop())
        top = pop() + memory[0]
        memory[1] += pop()
    }
}
var vm = VM()
vm.step()
print(vm.memory, vm.out, vm.top, vm.stack)

// #136: an index that reads the collection being changed
struct Run { var ch: Character; var count: Int }
var runs = [Run(ch: "a", count: 1)]
runs[runs.count - 1].count += 2
runs[runs.count - 1].ch = "b"
var grid = [[1, 2], [3, 4, 5]]
grid[1][grid[1].count - 1] += 100
var xs = [1, 2, 3]
xs[xs.count - 1] *= 10
print(runs[0].ch, runs[0].count, grid, xs)
var counts = [[1, 2], [3]]
counts[counts.count - 1][0] += 10
counts[counts.count - 1][counts[0].count - 2] = 7
counts[0][counts[0].count - 1] -= 1
print(counts)

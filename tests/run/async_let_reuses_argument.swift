// `async let` whose initializer reads a value that is used again afterwards.
func total(_ xs: [Int]) async -> Int { xs.reduce(0, +) }
func longest(_ names: [String]) async -> String { names.max { $0.count < $1.count } ?? "" }

func run() async {
    let xs = [1, 2, 3, 4]
    let names = ["ann", "bartholomew", "cy"]
    async let a = total(xs)
    async let b = longest(names)
    print(xs.count, names.first!)
    let (t, l) = await (a, b)
    print(t, l, xs, names)
}

await run()
let ys = [10, 20]
async let s = total(ys)
print(ys)
print(await s)

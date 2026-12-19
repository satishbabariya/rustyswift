// `some P` nested in a parameter type, and the unbounded range `xs[...]`
protocol Animal { var name: String { get }; func sound() -> String }
extension Animal { func greet() -> String { "\(name): \(sound())" } }
struct Cat: Animal { let name: String; func sound() -> String { "meow" } }
struct Cow: Animal { let name: String; func sound() -> String { "moo" } }
func chorus(_ xs: [some Animal]) -> String { xs.map { $0.greet() }.joined(separator: "; ") }
func loudest(_ x: (some Animal)?) -> String { x?.greet() ?? "silence" }
print(chorus([Cat(name: "a"), Cat(name: "b")]), chorus([Cow(name: "c")]))
let noCat: Cat? = nil
print(loudest(Cow(name: "d")), loudest(noCat))
var memo: [String: Int] = [:]
func ways(_ n: Int, _ coins: ArraySlice<Int>) -> Int {
    if n == 0 { return 1 }
    guard n > 0, let c = coins.first else { return 0 }
    let key = "\(n)-\(coins.count)"
    if let v = memo[key] { return v }
    let r = ways(n - c, coins) + ways(n, coins.dropFirst())
    memo[key] = r
    return r
}
let coins = [1, 5, 10, 25, 50]
print(ways(100, coins[...]), Array(coins[...]).count, "hello"[...])

func apply(_ f: (Int) -> Int, to x: Int) -> Int { f(x) }
func apply(_ f: (String) -> String, to x: String) -> String { f(x) }
print(apply({ $0 + 1 }, to: 1), apply({ $0 + "!" }, to: "a"))
let fs: [(Int) -> Int] = [{ $0 * 2 }, { $0 - 1 }]
print(fs.map { apply($0, to: 10) })

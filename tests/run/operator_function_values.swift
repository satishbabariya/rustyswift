let fs: [(Int) -> Int] = [{ $0 + 1 }, { $0 * 2 }]
print(fs.map { $0(5) })
let ds: [String: (Int) -> Int] = ["inc": { $0 + 1 }, "dbl": { $0 * 2 }]
print(ds["dbl"]!(5))
let ops: [String: (Int, Int) -> Int] = ["+": (+), "-": (-), "max": max]
print(ops["-"]!(7, 3), ops["max"]!(7, 3))
let arr: [(Int, Int) -> Int] = [(+), (*)]
print(arr[1](3, 4))

func add(_ a: Int, _ b: Int) -> Int { a + b }
let d: [String: (Int, Int) -> Int] = ["add": add]
let f: (Int, Int) -> Int = add
let g: (Int, Int) -> Int = max
print(d["add"]!(1, 2), f(3, 4), g(1, 9))

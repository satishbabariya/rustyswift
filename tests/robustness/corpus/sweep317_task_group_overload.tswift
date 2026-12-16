func square(_ x: Int) -> Int { x * x }
func square(_ x: Double) -> Double { x * x }
let total = await withTaskGroup(of: Int.self) { group in
    for i in 1...3 { group.addTask { square(i) } }
    var s = 0
    for await v in group { s += v }
    return s
}
print(total, square(1.5))

// A closure passed to `map`, `filter`, `forEach`, … may throw; the call needs `try`, and the
// first error stops the calls and is the call's error (Swift's `rethrows`).
enum CheckError: Error {
    case negative(Int)
}

func check(_ x: Int) throws -> Int {
    if x < 0 { throw CheckError.negative(x) }
    return x * 10
}

struct Box {
    var value: Int
}

func run(_ xs: [Int]) throws {
    print(try xs.map { try check($0) })
    print(try xs.filter { try check($0) > 10 })
    print(try xs.compactMap { x in x == 2 ? nil : try check(x) })
    print(try xs.contains(where: { try check($0) == 30 }))
    print(try xs.allSatisfy { try check($0) > 0 })
    print(try xs.first(where: { try check($0) >= 20 }) ?? -1)
    var seen: [Int] = []
    try xs.forEach { seen.append(try check($0)) }
    print(seen)
}

do {
    try run([1, 2, 3])
    try run([1, -2, 3])
} catch CheckError.negative(let n) {
    print("negative:", n)
}

let boxes = [Box(value: 4), Box(value: -5), Box(value: 6)]
var calls = 0
let r = try? boxes.map { b -> Int in
    calls += 1
    return try check(b.value)
}
print(r ?? [], calls)
let names = try boxes.filter { $0.value > 0 }.map { try check($0.value) }
print(names)

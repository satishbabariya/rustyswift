// Typed throws and the Result type.
enum MathError: Error {
    case divideByZero
    case negative(Int)
}

func divide(_ a: Int, by b: Int) throws(MathError) -> Int {
    if b == 0 { throw .divideByZero }
    return a / b
}

func safeSqrt(_ x: Int) -> Result<Int, MathError> {
    if x < 0 { return .failure(.negative(x)) }
    var r = 0
    while (r + 1) * (r + 1) <= x {
        r += 1
    }
    return .success(r)
}

do {
    print(try divide(10, by: 3))
    print(try divide(1, by: 0))
} catch MathError.divideByZero {
    print("division by zero")
} catch {
    print("other \(error)")
}

for x in [16, 15, -4] {
    switch safeSqrt(x) {
    case .success(let r):
        print("sqrt(\(x)) = \(r)")
    case .failure(let e):
        print("failed: \(e)")
    }
}

let results = [safeSqrt(9), safeSqrt(-1)]
print(results.map { r in (try? r.get()) ?? -1 })
let m = safeSqrt(49).map { $0 * 10 }
if case .success(let v) = m {
    print(v)
}

func checked(_ x: Int) throws(MathError) -> Int {
    let a = try divide(100, by: x)
    return try safeSqrt(a).get()
}
print(try? checked(4), try? checked(0), try? checked(-1))

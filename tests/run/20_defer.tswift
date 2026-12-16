enum E: Error { case bad }
func work(_ n: Int) -> Int {
    var log = [String]()
    defer { print("leaving work(\(n))") }
    if n < 0 {
        return -1
    }
    for i in 0..<3 {
        defer { print("  end of iteration \(i)") }
        if i == 1 { continue }
        if i == n { break }
        print("  body \(i)")
    }
    log.append("done")
    return log.count
}
func risky(_ fail: Bool) throws -> Int {
    defer { print("risky cleanup") }
    if fail { throw E.bad }
    return 1
}
func caller(_ fail: Bool) throws -> Int {
    defer { print("caller cleanup") }
    let v = try risky(fail)
    print("got \(v)")
    return v + 1
}
func counter() -> Int {
    var count = 0
    defer { count += 100; print("count is \(count)") }
    count += 1
    return count
}
print(work(-1))
print(work(2))
do {
    print(try caller(false))
    _ = try caller(true)
} catch {
    print("caught")
}
print(counter())
do {
    defer { print("do cleanup") }
    defer { print("runs first") }
    print("in do")
}

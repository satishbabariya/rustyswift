// `try` over an expression whose throwing call is a Result's `get()`
enum PE: Error { case bad }
func parse(_ s: String) -> Result<Int, PE> { Int(s).map { .success($0) } ?? .failure(.bad) }
do {
    let v = try parse("9").get() * 2
    print(v)
    _ = try parse("no").get() + 1
} catch { print("caught", error) }
print(Result { try parse("9").get() * 2 })
print((try? parse("x").get() + 1) as Any)
func sum() throws -> Int { try parse("5").get() + parse("6").get() }
print(try! sum())
print(Result { -(try parse("3").get()) })

// a throwing closure passed to `map` of an array, an Optional, and a type's own `map`
enum E: Error { case bad }
struct Other { func map(_ f: (Int) -> Int) -> Int { f(1) } }
func f(_ x: Int) throws -> Int { if x < 0 { throw E.bad }; return x * 2 }
do {
    print(try [1, 2].map { try f($0) })
    print(Other().map { $0 + 1 })
    let o: Int? = 3
    let none: Int? = nil
    print(try o.map { try f($0) } ?? 0, try none.map { try f($0) } ?? 0)
    let neg: Int? = -1
    _ = try neg.map { try f($0) }
} catch { print("caught", error) }

enum E: Error { case bad }
func parse(_ s: String) throws -> Int { guard let n = Int(s) else { throw E.bad }; n }
func parse(_ c: Character) throws -> Int { try parse(String(c)) }
do {
    print(try parse("12"), try parse(Character("7")))
    _ = try parse("x")
} catch { print("caught") }

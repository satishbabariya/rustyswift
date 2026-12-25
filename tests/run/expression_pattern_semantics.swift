let target = "e\u{301}"
switch "\u{E9}" { case target: print("canonical"); default: print("no") }
switch [2] { case [1], [2]: print("one or two"); default: print("other") }
let a = 1, b = 2
switch 2 { case a, b: print("a or b"); default: print("neither") }
let expected: Int? = nil
switch expected { case expected: print("same optional"); default: print("diff") }
let n = 3; let o: Int? = 3
switch o { case n: print("promoted"); default: print("x") }
protocol Fetch { func get() async throws -> Int }
struct F: Fetch { func get() async -> Int { 7 } }
func use<T: Fetch>(_ t: T) async throws -> Int { try await t.get() }
print(try await use(F()), await F().get())
print(["\u{E9}"] == ["e\u{301}"])
switch ["\u{E9}"] { case ["e\u{301}"]: print("m"); default: print("n") }

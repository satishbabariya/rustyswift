func handle(_ x: Int) -> String { "i\(x)" }
func handle(_ x: String) -> String { "s\(x)" }
var handlers: [(Int) -> String] = []
handlers.append { handle($0) }
handlers.append { handle("\($0)") }
print(handlers.map { $0(5) })

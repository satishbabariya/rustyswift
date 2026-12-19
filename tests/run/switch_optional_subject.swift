// A literal, range or enum-case pattern matches the wrapped value of an optional subject
enum Dir { case north, south }
func classify(_ a: Int?) -> String {
    switch a { case 1: return "one"; case 2...5: return "few"; case nil: return "nil"; default: return "many" }
}
print([1, 3, nil, 9].map(classify))
let s: String? = "hi"
switch s { case "hi": print("hi"); default: print("other") }
let c: Character? = "n"
switch c { case "n": print("n"); case nil: print("nil"); case let x?: print(x) }
let d: Dir? = .south
switch d { case .north: print("N"); case .south: print("S"); case nil: print("none") }
// the subject stays usable after a text pattern matched its value
func example() {
    let s: String? = "hi"
    switch s { case "hi": print("matched"); default: break }
    switch s { case "a"..."m": print("a-m"); default: print("later") }
    print(s ?? "nil")
}
example()

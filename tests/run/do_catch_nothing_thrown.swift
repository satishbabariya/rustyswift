// A `do` whose body throws nothing: its `catch` clauses never run, and Swift warns. (The
// clauses used to need an error type the body never gave: "type annotations needed".)
// warning: 'catch' block is unreachable because no errors are thrown in 'do' block
// not-warning: CatchDyn
enum LoadError: Error { case missing(String) }
func load(_ key: String) -> String {
    var found = "none"
    do {
        found = key.uppercased()
    } catch LoadError.missing(let k) {
        print("missing \(k)")
    } catch {
        print("other")
    }
    return found
}
print(load("a"))

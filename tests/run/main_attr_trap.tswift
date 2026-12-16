// `@main` with a synchronous throwing `main`: an error thrown out of it ends the program.
// trap: Error raised at top level
enum Failure: Error { case boom }

@main
enum Tool {
    static func run(_ n: Int) throws -> Int {
        if n > 1 { throw Failure.boom }
        return n
    }
    static func main() throws {
        print("start \(try run(1))")
        print(try run(2))
        print("unreachable")
    }
}

// A generic method meeting a protocol requirement prints a value of its type parameter (the
// requirement has no `CustomStringConvertible` constraint, and the witness may not add one)
protocol Logger {
    func log<T>(_ t: T) -> String
}
struct Plain: Logger {
    func log<T>(_ t: T) -> String { "plain \(t)" }
}
struct Printer: Logger {
    func log<T>(_ t: T) -> String { print(t); return "printed" }
}
func use<L: Logger>(_ l: L) -> String { l.log(42) + " " + l.log("s") }
print(use(Plain()), use(Printer()))
print(Plain().log([1, 2]))

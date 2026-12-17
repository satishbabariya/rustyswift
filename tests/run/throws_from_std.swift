// `try` on a std call in a `throws(AppError)` function converts the std error with an unlabeled
// `init(_:)` of AppError (Rust's `From`, #427).
enum AppError: Error {
    case io(std.io.ErrorKind)
    case parse(String)
    case code(Int)
    init(_ e: std.io.Error) { self = .io(e.kind()) }
    init(_ other: AppError) { self = other }
}
extension AppError {
    init(_ e: std.num.ParseIntError) { self = .parse(e.to_string()) }
}
struct Wrapped: Error {
    var message: String
    init(message: String) { self.message = message }
    init(_ e: AppError) { message = "wrapped \(e)" }
}

func load(_ p: String) throws(AppError) -> String {
    try std.fs.read_to_string(p)
}
func number(_ s: String) throws(AppError) -> Int {
    let n: Int = try s.parse()
    if n < 0 { throw AppError.code(n) }
    return n
}
func outer(_ s: String) throws(Wrapped) -> Int {
    try number(s) * 2
}

do {
    _ = try load("/no/such/file")
} catch .io(let kind) {
    print("io", kind)
} catch {
    print("other", error)
}
print((try? number("12"))!, (try? number("x")) == nil)
do {
    _ = try number("-3")
} catch {
    print(error)
}
do {
    print(try outer("21"))
    _ = try outer("y")
} catch {
    print(error.message)
}

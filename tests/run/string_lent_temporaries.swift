// A `String` temporary lent to a Rust method (an interpolation, a call result) lives as long as
// what the statement binds: `let it = csv.split("\(sep)")` used later, and `let t = "  x ".trim()`
// (#427)
let csv = "a;b;;c"
let sep = ";"
func label(_ s: String) -> String { s }
// iterators that borrow their pattern, kept in a `let` or `var`
let it = csv.split("\(sep)")
var back = csv.rsplit(label(sep))
let ms = csv.matches("\(sep)")
let terms = csv.split_terminator(label(sep))
let two = csv.splitn(2, "\(sep)")
print(it.count(), back.next(), ms.count(), terms.count(), two.map { String($0) })
// a reassigned `var`
var pieces = csv.split(sep)
pieces = csv.split("\(sep)\(sep)")
print(pieces.map { String($0) })
// receivers: a `&str` that borrows a temporary
let trimmed = "  x  ".trim()
let dashes = "\(sep)-x-\(sep)".trim_start_matches(label(sep))
print("[" + trimmed + "]", dashes)
// a crate function by its path that rustc finds takes a borrow, and returns one
let root = "/"
let path = std.path.Path.new("\(root)tmp")
print(path.has_root())
// in conditions, functions and closures
if let first = csv.split("\(sep)").next() {
    print(first)
}
guard let last = csv.rsplit("\(sep)").next() else { fatalError() }
print(last)
func count(_ s: String, _ p: String) -> Int {
    let parts = s.split("\(p)")
    var n = 0
    for x in parts where !x.is_empty() {
        n += 1
    }
    return n
}
print(count(csv, sep))
let counts = [csv, "x;y"].map { (s: String) -> Int in
    let parts = s.split("\(sep)")
    return parts.count()
}
print(counts)
// still usable afterwards
print(csv, sep)

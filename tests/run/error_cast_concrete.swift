// `error as? T`, `is`, `as!` on an `any Error` for a concrete error type: a program enum or
// struct (a copy) or a Rust error such as `std.io.Error` (a borrow, it cannot be copied; #427).
enum Oops: Error { case bad(Int) }
struct Note: Error { var text: String }
func io() throws -> String { try std.fs.read_to_string("/nope") }
func oops() throws { throw Oops.bad(3) }
do {
    _ = try io()
} catch {
    if let e = error as? std.io.Error {
        print("io", e.kind(), e)
    }
    print(error is std.io.Error, error is Oops, (error as? Oops) == nil)
}
do {
    try oops()
} catch {
    if let o = error as? Oops, case .bad(let n) = o { print("oops", n) }
    let o2 = error as! Oops
    var saved: [Oops] = []
    saved.append(o2)
    print(saved.count, error is Note)
}
let n: Result<Int, Error> = .failure(Note(text: "hi"))
if case .failure(let e) = n, let note = e as? Note { print(note.text) }
// a failed `as!` is a trap
do {
    try oops()
} catch {
    let _ = error as! Note
}
// trap: Could not cast value of type 'any Error' to 'Note'

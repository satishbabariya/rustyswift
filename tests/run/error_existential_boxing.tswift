// #271: a concrete error where `Error`, `Error?` or `[Error]` is expected is boxed.
enum E: Error { case a }
struct F: Error { let code: Int }
var last: Error? = nil
print(last == nil)
last = E.a
print(last == nil)
let other: Error? = F(code: 2)
var errs: [Error] = []
errs.append(E.a)
func g(_ e: Error?) -> String { e == nil ? "none" : "some" }
print(g(E.a), g(nil))
var any2: (any Error)? = nil
any2 = F(code: 1)
if let e = any2 { print(e) }
if let o = other { print(o) }
func h(_ e: Error) -> String { "\(e)" }
let plain: Error = E.a
print(h(E.a), plain, errs.count)
var lastError: Error?
for attempt in 1...3 {
    if attempt < 3 {
        lastError = F(code: attempt)
    }
}
if let e = lastError { print("last:", e) }

// `var x: T?` without an initializer starts as nil, locally and at the top level
func firstEven(_ xs: [Int]) -> Int? {
    var found: Int?
    for x in xs where found == nil && x % 2 == 0 { found = x }
    return found
}
var note: String?
func setNote() { note = "set" }
print(firstEven([1, 3, 4, 6]), firstEven([1]), note == nil)
setNote()
print(note!)

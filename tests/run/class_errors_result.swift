// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// The bindings of a pattern on a `Result` have its types: `e as? C` on `.failure(let e)` (#346).
class Failure: Error {
    let code: Int
    init(code: Int) { self.code = code }
}
final class Timeout: Failure {}
enum Plain: Error { case bad }

func run(_ n: Int) throws -> Int {
    if n == 1 { throw Timeout(code: 1) }
    if n == 2 { throw Failure(code: 2) }
    if n == 3 { throw Plain.bad }
    return n
}

for n in 0..<4 {
    let r: Result<Int, any Error> = Result { try run(n) }
    switch r {
    case .success(let v): print("ok", v)
    case .failure(let e):
        if let t = e as? Timeout { print("timeout", t.code) }
        else if let f = e as? Failure { print("failure", f.code) }
        else { print("other", e) }
    }
}
let r2: Result<Int, Failure> = .failure(Timeout(code: 9))
if case .failure(let e) = r2 { print(e is Timeout, e.code) }
let words: Result<String, Plain> = .success("swift")
if case .success(let w) = words { print(w.count, w.uppercased()) }
func check(_ r: Result<String, Failure>) -> String {
    switch r {
    case .success(let s): return s + "!"
    case .failure(let f):
        if f is Timeout { return "timed out " + String(f.code) }
        return "failed " + String(f.code)
    }
}
print(check(.success("done")), check(.failure(Timeout(code: 3))), check(.failure(Failure(code: 4))))
if case .failure(let e) = Result(catching: { try run(1) }), let t = e as? Timeout {
    print("caught", t.code)
}
switch Result<Int, any Error>(catching: { try run(2) }) {
case .success(let v): print(v)
case .failure(let e): print((e as? Failure)?.code ?? -1, e is Timeout)
}

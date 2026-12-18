// `any Error` values can be copied as in Swift: stored in properties, arrays, dictionaries and
// `Result`s, cast with `as?` (also from an optional), thrown again and caught by type.
enum NetError: Error, Equatable { case timeout, refused(port: Int) }
struct ParseError: Error { let line: Int }
final class Unauthorized: Error { let user: String; init(user: String) { self.user = user } }

final class Recorder {
    var lastError: Error?
    var errors: [Error] = []
    func run(_ body: () throws -> Void) {
        do {
            try body()
        } catch {
            lastError = error
            errors.append(error)
        }
    }
}

func describe(_ e: Error) -> String {
    switch e {
    case NetError.timeout: return "timeout"
    case NetError.refused(let p): return "refused \(p)"
    default:
        if let p = e as? ParseError { return "parse \(p.line)" }
        if let u = e as? Unauthorized { return "unauthorized \(u.user)" }
        return "other"
    }
}

let rec = Recorder()
rec.run { throw NetError.timeout }
rec.run { throw ParseError(line: 7) }
rec.run { throw Unauthorized(user: "kim") }
rec.run { throw NetError.refused(port: 80) }
print(rec.errors.count, rec.errors.map(describe))
if let n = rec.lastError as? NetError { print("last", n == .refused(port: 80)) }
print(rec.lastError is ParseError, (rec.lastError as? ParseError)?.line ?? -1)
let copy = rec.lastError
rec.lastError = nil
print(copy != nil, rec.lastError == nil)

// rethrowing a stored error: still caught by its type
func replay(_ e: Error) throws { throw e }
for e in rec.errors {
    do {
        try replay(e)
    } catch let p as ParseError {
        print("caught parse", p.line)
    } catch NetError.refused(let port) {
        print("caught refused", port)
    } catch {
        print("caught", describe(error))
    }
}

// errors in Results and dictionaries
func fetch(_ id: Int) -> Result<String, Error> {
    id % 2 == 0 ? .success("item\(id)") : .failure(NetError.refused(port: id))
}
var results: [Int: Result<String, Error>] = [:]
for id in 1...4 { results[id] = fetch(id) }
for (id, r) in results.sorted(by: { $0.key < $1.key }) {
    switch r {
    case .success(let s): print(id, s)
    case .failure(let e): print(id, describe(e))
    }
}
if case .failure(let e) = results[3]! { print("3 again:", describe(e)) }
let r: Result<Void, Error> = Result { try replay(ParseError(line: 9)) }
print((try? r.get()) == nil)
if case .failure(let e) = r { print(describe(e)) }

// Error handling across layers: parser and validation errors wrapped by a service layer into
// its own error enum, defer running on every exit, and try? collecting optional results.
enum ParseError: Error {
    case notANumber(String)
}

enum ValidationError: Error {
    case outOfRange(Int)
}

enum ServiceError: Error {
    case badInput(String)
    case rejected(Int)
}

func parse(_ s: String) throws -> Int {
    guard let n = Int(s) else { throw ParseError.notANumber(s) }
    return n
}

func validate(_ n: Int) throws -> Int {
    guard (1...100).contains(n) else { throw ValidationError.outOfRange(n) }
    return n
}

func handle(_ s: String) throws -> Int {
    print("handle", s)
    defer { print("done", s) }
    do {
        return try validate(try parse(copy s)) * 2
    } catch ParseError.notANumber(let text) {
        throw ServiceError.badInput(text)
    } catch ValidationError.outOfRange(let n) {
        throw ServiceError.rejected(n)
    }
}

for input in ["21", "abc", "500"] {
    do {
        print("ok", try handle(input))
    } catch ServiceError.badInput(let t) {
        print("bad input:", t)
    } catch ServiceError.rejected(let n) {
        print("rejected:", n)
    } catch {
        print("unexpected:", error)
    }
}
let results = ["5", "x", "0"].map { try? handle($0) }
print(results)

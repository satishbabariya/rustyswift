// Result values: flatMap with a function reference, map and mapError chaining, Result(catching:)
// around a throwing call, get() rethrowing into do/catch, and filtering failures.
// Ownership: each input is copied into the pipeline (valid Swift 5.9+).
enum AppError: Error, Equatable {
    case empty
    case tooLong(Int)
    case notNumeric
}

func nonEmpty(_ s: String) -> Result<String, AppError> {
    s.isEmpty ? .failure(.empty) : .success(s)
}

func short(_ s: String) -> Result<String, AppError> {
    s.count > 4 ? .failure(.tooLong(s.count)) : .success(s)
}

func number(_ s: String) throws -> Int {
    guard let n = Int(s) else { throw AppError.notNumeric }
    return n
}

for input in ["12", "", "123456", "ab"] {
    let r = nonEmpty(copy input)
        .flatMap(short)
        .flatMap { s in Result { try number(s) }.mapError { _ in AppError.notNumeric } }
        .map { $0 * 10 }
    switch r {
    case .success(let v): print(input, "->", v)
    case .failure(let e): print(input, "-> failed", e)
    }
}
do {
    let v = try short("hello").get()
    print(v)
} catch let e as AppError {
    print("caught", e, e == .tooLong(5))
} catch {
    print("other", error)
}
let results: [Result<Int, AppError>] = [.success(1), .failure(.empty), .success(3)]
let oks = results.compactMap { try? $0.get() }
let failures = results.filter {
    if case .failure = $0 {
        return true
    }
    return false
}
print(oks, failures.count)

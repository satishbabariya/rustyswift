// Result: map, flatMap, mapError, get(), init(catching:), switching and comparing.
enum NetError: Error, Equatable {
    case timeout
    case status(Int)
}

enum AppError: Error {
    case network(String)
}

func fetch(_ code: Int) -> Result<String, NetError> {
    switch code {
    case 200: return .success("ok")
    case 0: return .failure(.timeout)
    default: return .failure(.status(code))
    }
}

func describe(_ r: Result<Int, NetError>) -> String {
    switch r {
    case .success(let n): return "value \(n)"
    case .failure(.timeout): return "timed out"
    case .failure(.status(let c)) where c >= 500: return "server \(c)"
    case .failure(.status(let c)): return "client \(c)"
    }
}

let lengths = [200, 0, 404, 503].map { fetch($0).map { $0.count * 10 } }
print(lengths.map(describe))
let chained = fetch(200).flatMap { s -> Result<Int, NetError> in
    s == "ok" ? .success(1) : .failure(.status(-1))
}
print(describe(chained))
let failedChain = fetch(0).flatMap { _ in Result<Int, NetError>.success(99) }
print(describe(failedChain))

let mapped = fetch(404).mapError { e -> AppError in
    switch e {
    case .timeout: return .network("timeout")
    case .status(let c): return .network("HTTP \(c)")
    }
}
switch mapped {
case .success(let s): print("success", s)
case .failure(.network(let msg)): print("failure", msg)
}

do {
    let v = try fetch(200).get()
    print("got", v)
    let w = try fetch(0).get()
    print("got", w)
} catch {
    print("caught", error)
}
print((try? fetch(500).get()) == nil, try! fetch(200).get())

func risky(_ n: Int) throws -> Int {
    if n < 0 {
        throw AppError.network("negative")
    }
    return n * 2
}
let r1 = Result { try risky(21) }
let r2 = Result { try risky(-1) }
for r in [r1, r2] {
    switch r {
    case .success(let v): print("ok", v)
    case .failure(let e): print("err", e)
    }
}
print(fetch(0) == .failure(.timeout), fetch(200) == .success("ok"), fetch(1) == .failure(.status(2)))

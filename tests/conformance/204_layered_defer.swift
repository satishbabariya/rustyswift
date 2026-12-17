// Error handling across layers: a storage layer throws, a service layer wraps errors into
// its own type, defer blocks record cleanup order, and rethrows passes closures' errors on.
// Ownership: reused values are passed with `copy`; the trace is an explicit parameter
// (valid Swift 5.9+).
enum StorageError: Error {
    case missing(String)
    case locked
}

enum ServiceError: Error {
    case notFound(String)
    case unavailable(String)
}

final class Trace {
    var lines: [String] = []
    func add(_ s: String) {
        lines.append(s)
    }
}

func readRecord(_ key: String, _ store: [String: Int], locked: Bool, _ trace: Trace) throws -> Int {
    trace.add("open \(key)")
    defer { trace.add("close \(key)") }
    if locked {
        throw StorageError.locked
    }
    guard let v = store[key] else {
        throw StorageError.missing(copy key)
    }
    return v
}

func fetchTotal(_ keys: [String], _ store: [String: Int], locked: Bool, _ trace: Trace) throws -> Int {
    var total = 0
    defer { trace.add("total done") }
    for k in keys {
        do {
            total += try readRecord(copy k, copy store, locked: locked, copy trace)
        } catch StorageError.missing(let name) {
            throw ServiceError.notFound(name)
        } catch {
            throw ServiceError.unavailable("store locked at \(k)")
        }
    }
    return total
}

func applyAll(_ xs: [Int], _ f: (Int) throws -> Int) rethrows -> [Int] {
    var out: [Int] = []
    for x in xs {
        out.append(try f(x))
    }
    return out
}

let trace = Trace()
let store = ["a": 3, "b": 4, "c": 10]
let requests: [([String], Bool)] = [(["a", "b"], false), (["a", "z", "c"], false), (["c"], true)]
for (keys, locked) in requests {
    do {
        let t = try fetchTotal(keys, copy store, locked: locked, copy trace)
        print("total \(t)")
    } catch ServiceError.notFound(let k) {
        print("not found: \(k)")
    } catch ServiceError.unavailable(let why) {
        print("unavailable: \(why)")
    } catch {
        print("other")
    }
}
print(trace.lines.joined(separator: " | "))

print(applyAll([1, 2, 3]) { $0 * 10 })
do {
    let r = try applyAll([4, 0, 2]) { x -> Int in
        if x == 0 {
            throw StorageError.missing("zero")
        }
        return 12 / x
    }
    print(r)
} catch StorageError.missing(let what) {
    print("failed on \(what)")
} catch {
    print("other")
}

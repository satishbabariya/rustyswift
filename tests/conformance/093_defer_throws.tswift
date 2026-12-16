// defer ordering with throws: deferred blocks run in reverse order on every exit, including
// errors thrown from nested scopes, loops with early exits and rethrown errors.
enum TxError: Error {
    case failed(step: Int)
}

func step(_ n: Int, failAt: Int, _ log: inout [String]) throws -> Int {
    defer { log.append("leave step \(n)") }
    log.append("enter step \(n)")
    if n == failAt {
        throw TxError.failed(step: n)
    }
    return n * 10
}

func transaction(failAt: Int, _ log: inout [String]) throws -> Int {
    log.append("begin")
    defer { log.append("end") }
    var total = 0
    for i in 1...3 {
        defer { log.append("after \(i)") }
        total += try step(i, failAt: failAt, &log)
        if total > 25 {
            log.append("early exit")
            break
        }
    }
    defer { log.append("commit check \(total)") }
    return total
}

for failAt in [0, 2] {
    var log: [String] = []
    do {
        let t = try transaction(failAt: failAt, &log)
        log.append("result \(t)")
    } catch TxError.failed(let s) {
        log.append("failed at \(s)")
    }
    print(log.joined(separator: ", "))
}

func nested() -> String {
    var trace = ""
    do {
        defer { trace += "A" }
        do {
            defer { trace += "B" }
            trace += "1"
            throw TxError.failed(step: 9)
        }
    } catch {
        trace += "C"
    }
    defer { trace += "never seen" }
    trace += "2"
    return trace
}
print(nested())

func countdown() -> [Int] {
    var out: [Int] = []
    var n = 3
    while n > 0 {
        defer { n -= 1 }
        if n == 2 {
            continue
        }
        out.append(n)
    }
    return out
}
print(countdown())

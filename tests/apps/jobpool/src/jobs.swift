import std.collections.BTreeMap

/// The work a job asks for. Each kind is pure, so its result does not depend on which worker ran it.
enum Work {
    case primes(below: Int)
    case collatz(start: Int)
    case words(text: String)
    case checksum(bytes: [UInt8])
    case fail(reason: String)
}

struct Job {
    var id: Int
    var work: Work
}

enum JobError: Error, CustomStringConvertible {
    case rejected(id: Int, reason: String)

    var description: String {
        switch self {
        case .rejected(let id, let reason): return "job \(id) rejected: \(reason)"
        }
    }
}

struct Outcome {
    var id: Int
    var summary: String
    var cost: Int
}

func countPrimes(below n: Int) -> Int {
    if n < 3 { return 0 }
    var sieve = [Bool](repeating: true, count: n)
    sieve[0] = false
    sieve[1] = false
    var i = 2
    while i * i < n {
        if sieve[i] {
            var j = i * i
            while j < n {
                sieve[j] = false
                j += i
            }
        }
        i += 1
    }
    return sieve.filter { $0 }.count
}

func collatzSteps(_ start: Int) -> Int {
    var n = start
    var steps = 0
    while n != 1 {
        n = n % 2 == 0 ? n / 2 : 3 * n + 1
        steps += 1
    }
    return steps
}

/// Fletcher-16 over the bytes.
func fletcher16(_ bytes: [UInt8]) -> UInt16 {
    var a: UInt16 = 0
    var b: UInt16 = 0
    for byte in bytes {
        a = (a + UInt16(byte)) % 255
        b = (b + a) % 255
    }
    return (b << 8) | a
}

func perform(_ job: Job) throws(JobError) -> Outcome {
    switch job.work {
    case .primes(let n):
        let count = countPrimes(below: n)
        return Outcome(id: job.id, summary: "\(count) primes below \(n)", cost: n / 100)
    case .collatz(let start):
        let steps = collatzSteps(start)
        return Outcome(id: job.id, summary: "collatz(\(start)) takes \(steps) steps", cost: steps)
    case .words(let text):
        var counts = BTreeMap<String, Int>()
        for w in text.split_whitespace() {
            let word = w.to_lowercase()
            let n = counts.get(borrow word).copied().unwrap_or(0)
            counts.insert(word, n + 1)
        }
        var top = counts.iter().map { (String($0.0), $0.1.clone()) }
        top.sort { $0.1 > $1.1 || ($0.1 == $1.1 && $0.0 < $1.0) }
        let shown = top.prefix(3).map { "\($0.0)=\($0.1)" }.joined(separator: " ")
        return Outcome(id: job.id, summary: "\(counts.len()) distinct words, top: \(shown)", cost: Int(counts.len()))
    case .checksum(let bytes):
        let sum = fletcher16(bytes)
        return Outcome(id: job.id, summary: "fletcher16 = 0x\(sum, format: "04x")", cost: bytes.count)
    case .fail(let reason):
        throw JobError.rejected(id: job.id, reason: reason)
    }
}

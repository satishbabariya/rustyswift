import std.time.Instant
import std.time.Duration
import std.sync.atomic.Ordering

func makeJobs() -> [Job] {
    let texts = [
        "the quick brown fox jumps over the lazy dog the end",
        "to be or not to be that is the question",
        "a rose is a rose is a rose",
    ]
    var jobs: [Job] = []
    var id = 1
    for n in [1_000, 10_000, 50_000] {
        jobs.append(Job(id: id, work: .primes(below: n)))
        id += 1
    }
    for s in [27, 97, 871] {
        jobs.append(Job(id: id, work: .collatz(start: s)))
        id += 1
    }
    for t in texts {
        jobs.append(Job(id: id, work: .words(text: t)))
        id += 1
    }
    jobs.append(Job(id: id, work: .checksum(bytes: Array("abcde".utf8))))
    id += 1
    jobs.append(Job(id: id, work: .fail(reason: "malformed input")))
    id += 1
    jobs.append(Job(id: id, work: .checksum(bytes: Array("hello, worker pool".utf8))))
    return jobs
}

func runPool(workers: Int, jobs: [Job]) -> (reports: [Report], stats: Stats, started: Int) {
    var pool = Pool(size: workers)
    for job in jobs {
        pool.submit(job)
    }
    let reports = pool.finish()
    let stats = pool.stats.lock().unwrap().clone()
    return (reports, stats, Int(pool.started.load(Ordering.SeqCst)))
}

/// A two-stage pipeline: a producer thread, a squaring stage and the main thread summing.
func pipeline(count: Int) -> Int {
    let (numbersTx, numbersRx) = std.sync.mpsc.channel()
    let (squaresTx, squaresRx) = std.sync.mpsc.sync_channel(4.try_into().unwrap())
    let producer = std.thread.spawn {
        for i in 1...count {
            numbersTx.send(i).unwrap()
        }
    }
    let squarer = std.thread.spawn {
        for n in numbersRx.iter() {
            squaresTx.send(n * n).unwrap()
        }
    }
    var total = 0
    for sq in squaresRx {
        total += sq
    }
    producer.join().unwrap()
    squarer.join().unwrap()
    return total
}

/// `std.thread.scope`: threads that borrow from the caller, no `Arc` needed.
func parallelSum(_ xs: [Int], parts: Int) -> Int {
    let chunk = (xs.count + parts - 1) / parts
    var sums = [Int](repeating: 0, count: parts)
    std.thread.scope { s in
        var handles: [std.thread.ScopedJoinHandle<Int>] = []
        for slice in xs.chunks(chunk.try_into().unwrap()) {
            handles.append(s.spawn { slice.iter().sum() })
        }
        for (i, h) in handles.into_iter().enumerate() {
            sums[Int(i)] = h.join().unwrap()
        }
    }
    return sums.reduce(0, +)
}

let clock = Instant.now()
let jobs = makeJobs()
print("\(jobs.count) jobs")
for workers in [1, 3, 4] {
    let run = runPool(workers: workers, jobs: jobs)
    print("")
    print("== \(workers) worker(s) ==")
    for r in run.reports {
        switch r {
        case .done(let o): print("#\(o.id, format: "02") \(o.summary)")
        case .failed(_, let message): print("error: \(message)")
        }
    }
    let s = run.stats
    print("completed \(s.completed), failed \(s.failed), cost \(s.cost), started \(run.started)")
    print("per-worker total \(s.perWorker.reduce(0, +)) over \(s.perWorker.count) workers")
}

print("")
print("pipeline sum of squares 1...100 = \(pipeline(count: 100))")
let xs = Array(1...1000)
print("scoped sum 1...1000 = \(parallelSum(xs, parts: 4))")
let elapsed = clock.elapsed()
print("finished within a minute: \(elapsed < Duration.from_secs(60))")

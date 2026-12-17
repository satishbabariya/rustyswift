import std.thread
import std.sync
import std.sync.mpsc
import std.sync.atomic
import std.time

/// What a worker sends back to the pool.
enum Report {
    case done(Outcome)
    case failed(id: Int, message: String)
}

/// Totals every worker adds to under the lock.
struct Stats {
    var completed = 0
    var failed = 0
    var cost = 0
    var perWorker: [Int] = []
}

/// A fixed set of worker threads that take jobs from one shared queue.
///
/// The queue is an `mpsc` receiver behind `Arc<Mutex<…>>`, the usual Rust shape for a channel
/// with several consumers; results come back on a second channel.
struct Pool: ~Copyable {
    let size: Int
    private var sender: mpsc.Sender<Job>?
    private let reports: mpsc.Receiver<Report>
    private var workers: [thread.JoinHandle<Int>] = []
    let stats: Arc<Mutex<Stats>>
    let started: Arc<AtomicUsize>

    init(size: Int) {
        self.size = size
        let (jobTx, jobRx) = mpsc.channel()
        let (reportTx, reportRx) = mpsc.channel()
        let queue = Arc.new(Mutex.new(jobRx))
        let stats = Arc.new(Mutex.new(Stats(perWorker: [Int](repeating: 0, count: size))))
        let started = Arc.new(AtomicUsize.new(0))
        for index in 0..<size {
            // the closure owns what it captures: each worker gets its own `Arc`s and sender
            workers.append(thread.spawn {
                workerLoop(index: index, queue: queue, reports: reportTx, stats: stats, started: started)
            })
        }
        self.stats = stats
        self.started = started
        sender = jobTx
        reports = reportRx
    }

    func submit(_ job: Job) {
        sender!.send(job).unwrap()
    }

    /// Closes the queue, waits for every worker and returns the reports in job order.
    mutating func finish() -> [Report] {
        sender = nil
        var handled = 0
        while let handle = workers.popLast() {
            handled += handle.join().unwrap()
        }
        var out: [Report] = []
        while let r = reports.try_recv().ok() {
            out.append(r)
        }
        precondition(handled == out.count, "every job reports once")
        return out.sorted { reportID($0) < reportID($1) }
    }
}

func reportID(_ r: Report) -> Int {
    switch r {
    case .done(let o): return o.id
    case .failed(let id, _): return id
    }
}

/// Takes jobs until the queue is closed; returns how many it handled.
func workerLoop(index: Int, queue: Arc<Mutex<mpsc.Receiver<Job>>>, reports: mpsc.Sender<Report>, stats: Arc<Mutex<Stats>>, started: Arc<AtomicUsize>) -> Int {
    var handled = 0
    while true {
        // hold the lock only while taking a job
        let next = queue.lock().unwrap().recv()
        guard let job = next.ok() else { break }
        started.fetch_add(1, Ordering.SeqCst)
        handled += 1
        do {
            let outcome = try perform(job)
            var s = stats.lock().unwrap()
            s.completed += 1
            s.cost += outcome.cost
            s.perWorker[index] += 1
            drop(s)
            reports.send(Report.done(outcome)).unwrap()
        } catch {
            var s = stats.lock().unwrap()
            s.failed += 1
            s.perWorker[index] += 1
            drop(s)
            reports.send(Report.failed(id: job.id, message: "\(error)")).unwrap()
        }
    }
    return handled
}

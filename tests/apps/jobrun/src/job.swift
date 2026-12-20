import std.collections.BTreeMap
import std.collections.BTreeSet
import std.process.Command
import std.process.Output
import std.time.Duration
import std.time.Instant

struct Job {
    let name: String
    let program: String
    let args: [String]
    let after: [String]
    /// The text the job's output must contain to pass.
    let expect: String?
}

enum Outcome {
    case passed(output: String)
    case failed(reason: String)
    case skipped(because: String)
}

enum PlanError: Error, CustomStringConvertible {
    case unknownDependency(job: String, missing: String)
    case cycle([String])

    var description: String {
        switch self {
        case .unknownDependency(let job, let missing): return "job '\(job)' depends on unknown job '\(missing)'"
        case .cycle(let names): return "dependency cycle among: \(names.joined(separator: ", "))"
        }
    }
}

/// The order to run `jobs` in: each after the jobs it depends on, ties broken by name (Kahn's
/// algorithm over a BTreeSet of ready jobs).
func plan(_ jobs: [Job]) throws(PlanError) -> [String] {
    var waiting = BTreeMap<String, Int>()
    var dependents = BTreeMap<String, [String]>()
    for job in jobs {
        waiting.insert(job.name, job.after.count)
    }
    for job in jobs {
        for dep in job.after {
            guard waiting.contains_key(borrow dep) else {
                throw PlanError.unknownDependency(job: job.name, missing: dep)
            }
            dependents.entry(dep).or_default().push(job.name)
        }
    }
    var ready = BTreeSet<String>()
    for (name, n) in waiting.iter() where n == 0 {
        ready.insert(copy name)
    }
    var order: [String] = []
    while let next = ready.pop_first() {
        order.append(next)
        if let ds = dependents.get(borrow next) {
            for d in ds {
                var left = waiting.get_mut(borrow d.pointee).unwrap()
                left.pointee -= 1
                if left.pointee == 0 {
                    ready.insert(copy d)
                }
            }
        }
    }
    if order.count < jobs.count {
        throw PlanError.cycle(jobs.map { $0.name }.filter { !order.contains($0) })
    }
    return order
}

/// Runs one job as a child process and checks its output.
func execute(_ job: Job) -> (Outcome, Duration) {
    let start = Instant.now()
    var cmd = Command.new(job.program)
    for a in job.args {
        cmd.arg(a)
    }
    do {
        let out: Output = try cmd.output()
        let text = String.from_utf8_lossy(borrow out.stdout).trim_end().to_string()
        if !out.status.success() {
            return (.failed(reason: "exit status \(out.status.code().unwrap_or(-1))"), start.elapsed())
        }
        if let want = job.expect, !text.contains(want) {
            return (.failed(reason: "output '\(text)' lacks '\(want)'"), start.elapsed())
        }
        return (.passed(output: text), start.elapsed())
    } catch let e as std.io.Error {
        return (.failed(reason: "cannot start \(job.program): \(e.kind())"), start.elapsed())
    } catch {
        return (.failed(reason: "\(error)"), start.elapsed())
    }
}

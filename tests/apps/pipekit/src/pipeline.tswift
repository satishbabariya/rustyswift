public enum PipelineError: Error, CustomStringConvertible {
    case duplicate(String)
    case unknownDependency(job: String, missing: String)
    case cycle([String])

    public var description: String {
        switch self {
        case .duplicate(let name): return "two jobs are named \(name)"
        case let .unknownDependency(job, missing): return "\(job) needs \(missing), which is not a job"
        case .cycle(let names): return "dependency cycle among \(names.joined(separator: ", "))"
        }
    }
}

/// The results of a run, in the order the jobs ran.
public struct Report {
    public let results: [(job: String, outcome: Outcome)]
    public let cost: Int

    public var failed: [String] {
        results.filter { $0.outcome.isFailure }.map { $0.job }
    }

    public var succeeded: Bool { failed.isEmpty }
}

/// Jobs with dependencies between them, run in dependency order.
public final class Pipeline {
    public let title: String
    private var jobs: [Job] = []
    private var names: Set<String> = []

    public init(_ title: String) {
        self.title = title
    }

    public var count: Int { jobs.count }

    public func add(_ job: Job) throws {
        guard !names.contains(job.name) else { throw PipelineError.duplicate(job.name) }
        names.insert(job.name)
        jobs.append(job)
    }

    /// The jobs in an order where each comes after its dependencies; among jobs that are ready
    /// together, the one added first goes first.
    public func order() throws -> [Job] {
        for job in borrow jobs {
            for d in borrow job.dependencies where !names.contains(d) {
                throw PipelineError.unknownDependency(job: job.name, missing: copy d)
            }
        }
        var done: Set<String> = []
        var ordered: [Job] = []
        while ordered.count < jobs.count {
            guard let next = jobs.first(where: { !done.contains($0.name) && $0.dependencies.allSatisfy { done.contains($0) } }) else {
                throw PipelineError.cycle(jobs.map { $0.name }.filter { !done.contains($0) })
            }
            done.insert(next.name)
            ordered.append(next)
        }
        return ordered
    }

    /// Runs every job in order. A job whose dependency failed or was skipped because of a
    /// failure is not run.
    public func run(in workspace: Workspace) throws -> Report {
        var results: [(job: String, outcome: Outcome)] = []
        var broken: Set<String> = []
        var cost = 0
        for job in try order() {
            if let bad = job.dependencies.first(where: { broken.contains($0) }) {
                broken.insert(job.name)
                results.append((job: job.name, outcome: .skipped("\(bad) failed")))
                continue
            }
            let outcome = job.run(in: copy workspace)
            if outcome.isFailure {
                broken.insert(job.name)
            } else if outcome == .success {
                cost += job.cost
            }
            results.append((job: job.name, outcome: outcome))
        }
        return Report(results: results, cost: cost)
    }
}

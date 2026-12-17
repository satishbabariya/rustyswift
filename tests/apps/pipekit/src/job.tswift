/// A step of a pipeline. Subclasses override `execute(in:)`, and may override `shouldRun(in:)`
/// and `cost`. Jobs are equal when their names are, so a pipeline holds one job per name.
open class Job: Hashable, CustomStringConvertible {
    public let name: String
    public let dependencies: [String]

    public init(name: String, after dependencies: [String] = []) {
        self.name = name
        self.dependencies = dependencies
    }

    /// Whether the job has anything to do; a job that does not run is skipped.
    open func shouldRun(in workspace: Workspace) -> Bool {
        true
    }

    /// The job's work.
    open func execute(in workspace: Workspace) -> Outcome {
        .failure("\(name) has nothing to execute")
    }

    /// A relative cost, for the report.
    open var cost: Int { 1 }

    open var kind: String { "job" }

    /// Runs the job unless it says it has nothing to do, and logs the outcome.
    public final func run(in workspace: Workspace) -> Outcome {
        guard shouldRun(in: copy workspace) else {
            workspace.note("\(name): skipped")
            return .skipped("up to date")
        }
        let outcome = execute(in: copy workspace)
        workspace.note("\(name): \(outcome)")
        return outcome
    }

    public var description: String { "\(kind) \(name)" }

    public static func == (a: Job, b: Job) -> Bool {
        a.name == b.name
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(name)
    }
}

/// A job that runs a command: it writes the command's "output" to `out/<name>`.
open class CommandJob: Job {
    public let command: String

    public init(name: String, command: String, after dependencies: [String] = []) {
        self.command = command
        super.init(name: name, after: dependencies)
    }

    override open func execute(in workspace: Workspace) -> Outcome {
        workspace.write("out/\(name)", "$ \(command)")
        return .success
    }

    override open var kind: String { "command" }
}

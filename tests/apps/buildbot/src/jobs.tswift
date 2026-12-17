import PipeKit

/// Compiles `src/<module>.swift` to `build/<module>.o`; up to date when the object exists.
class Compile: Job {
    let module: String

    init(_ module: String, after dependencies: [String] = []) {
        self.module = module
        super.init(name: "compile-\(module)", after: dependencies.map { "compile-\($0)" })
    }

    override func shouldRun(in workspace: Workspace) -> Bool {
        !workspace.exists("build/\(module).o")
    }

    override func execute(in workspace: Workspace) -> Outcome {
        guard let source = workspace.read("src/\(module).swift") else {
            return .failure("no source for \(module)")
        }
        let lines = source.split(separator: "\n").count
        workspace.write("build/\(module).o", "object of \(module), \(lines) lines")
        return .success
    }

    override var cost: Int { 2 }
    override var kind: String { "compile" }
}

/// A compile that refuses sources with a `TODO` left in them.
final class StrictCompile: Compile {
    override func execute(in workspace: Workspace) -> Outcome {
        if let source = workspace.read("src/\(module).swift"), source.contains("TODO") {
            return .failure("\(module) still has a TODO")
        }
        return super.execute(in: workspace)
    }

    override var kind: String { "strict compile" }
}

/// Runs the test suites of the given modules; turned off by `config/skip-tests`.
final class RunTests: Job {
    let modules: [String]

    init(_ modules: [String]) {
        self.modules = modules
        super.init(name: "test", after: modules.map { "compile-\($0)" })
    }

    override func shouldRun(in workspace: Workspace) -> Bool {
        !workspace.exists("config/skip-tests")
    }

    override func execute(in workspace: Workspace) -> Outcome {
        let missing = modules.filter { !workspace.exists("build/\($0).o") }
        guard missing.isEmpty else {
            return .failure("not built: \(missing.joined(separator: ", "))")
        }
        workspace.write("out/test", "\(modules.count) suites passed")
        return .success
    }

    override var cost: Int { 3 }
    override var kind: String { "tests" }
}

/// Packs everything under `build/` into `dist/app.tgz`, after running its command.
final class Archive: CommandJob {
    init(after dependencies: [String]) {
        super.init(name: "archive", command: "tar czf app.tgz build", after: dependencies)
    }

    override func execute(in workspace: Workspace) -> Outcome {
        let outcome = super.execute(in: copy workspace)
        guard outcome == .success else { return outcome }
        let objects = workspace.list("build/")
        workspace.write("dist/app.tgz", objects.joined(separator: "+"))
        return objects.isEmpty ? .failure("nothing to archive") : .success
    }

    override var kind: String { "archive" }
}

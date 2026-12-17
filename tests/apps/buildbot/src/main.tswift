import PipeKit

let sources = [
    "src/core.swift": "struct Core {}\nfunc boot() {}\nlet version = 3",
    "src/net.swift": "import Core\nfunc fetch() {}",
    "src/app.swift": "import Core\nimport Net\n// entry\nmain()",
]

func release() -> Pipeline {
    let p = Pipeline("release")
    do {
        // added out of order on purpose: the pipeline sorts them
        try p.add(Archive(after: ["test"]))
        try p.add(RunTests(["core", "net", "app"]))
        try p.add(StrictCompile("app", after: ["core", "net"]))
        try p.add(Compile("net", after: ["core"]))
        try p.add(Compile("core"))
    } catch {
        print("bad pipeline: \(error)")
    }
    return p
}

func show(_ pipeline: borrowing Pipeline, in workspace: borrowing Workspace, with reporter: Reporter) {
    do {
        let report = try pipeline.run(in: copy workspace)
        print(reporter.render(pipeline.title, report))
    } catch {
        print("\(pipeline.title): \(error)")
    }
}

print("== plan ==")
let pipeline = release()
let jobs = try pipeline.order()
for (i, job) in jobs.enumerated() {
    let after = job.dependencies.isEmpty ? "" : " after \(job.dependencies.joined(separator: ", "))"
    print("\(i + 1). \(job)\(after)")
}

print("")
let ws = Workspace(files: copy sources)
show(pipeline, in: ws, with: Reporter())
print("files:", ws.list("").joined(separator: " "))
print("archive:", ws.read("dist/app.tgz") ?? "-")

print("")
// a second run: the objects are there, so the compiles are skipped
show(pipeline, in: ws, with: CompactReporter())

print("")
print("== job kinds ==")
var byKind: [String: [String]] = [:]
for job in borrow jobs {
    switch job {
    case let c as Compile:
        byKind["compile", default: []].append(c.module)
    case is RunTests, is Archive:
        byKind["ship", default: []].append(job.name)
    default:
        byKind["other", default: []].append(job.name)
    }
}
for kind in byKind.keys.sorted() {
    print("\(kind): \(byKind[kind]!.joined(separator: " "))")
}
let strict = jobs.compactMap { $0 as? StrictCompile }.map { $0.module }
let totalCost = jobs.reduce(0) { $0 + $1.cost }
print("strict: \(strict), cost if all run: \(totalCost)")

print("")
print("== broken ==")
var broken = sources
broken["src/app.swift"] = "import Core\n// TODO: main"
broken["config/skip-tests"] = "1"
let ws2 = Workspace(files: broken)
show(release(), in: ws2, with: MarkdownReporter())
print("log:")
for entry in borrow ws2.log {
    print("  " + entry)
}

print("")
print("== sets of jobs ==")
// jobs are Hashable by name: the same name in another pipeline is the same job
let nightly: [Job] = [Compile("core"), RunTests(["core"]), CommandJob(name: "docs", command: "make docs")]
let releaseSet = Set(jobs)
let nightlySet = Set(nightly)
print("in both:", releaseSet.intersection(nightlySet).map { $0.name }.sorted())
print("nightly only:", nightlySet.subtracting(releaseSet).map { $0.description }.sorted())
print("all:", releaseSet.union(nightlySet).count)
var runs: [Job: Int] = [:]
for job in jobs + nightly {
    runs[job, default: 0] += 1
}
print("runs:", runs.map { "\($0.key.name)=\($0.value)" }.sorted().joined(separator: " "))

print("")
print("== errors ==")
let bad = Pipeline("bad")
do {
    try bad.add(Compile("core"))
    try bad.add(Compile("core"))
} catch {
    print(error)
}
let loose = Pipeline("loose")
try loose.add(Compile("ui", after: ["widgets"]))
show(loose, in: Workspace(), with: Reporter())
let loop = Pipeline("loop")
try loop.add(Compile("a", after: ["c"]))
try loop.add(Compile("b", after: ["a"]))
try loop.add(Compile("c", after: ["b"]))
try loop.add(Compile("d"))
show(loop, in: Workspace(), with: Reporter())
let empty = Pipeline("nothing to archive")
try empty.add(Archive(after: []))
show(empty, in: Workspace(), with: MarkdownReporter())

// flags: -strict-concurrency=complete
// warning: sending value of non-Sendable type '() async -> ()' risks causing data races; this is an error in the Swift 6 language mode
// warning: passing closure as a 'sending' parameter risks causing data races between code in the current isolation context and concurrent execution of the closure; this is an error in the Swift 6 language mode
// warning: closure captures 'log' which is accessible to code in the current isolation context
// Swift 5 mode with complete concurrency checking (as with `--threads`): region isolation's
// errors are warnings, and the program runs (swiftc 6.4.4 warns the same).
final class Log {
    var lines: [String] = []
    func add(_ s: String) { lines.append(s) }
}

func record(_ log: Log) async {
    let t = Task { log.add("from a task") }
    await t.value
}

func run() async {
    let log = Log()
    let t = Task { log.add("first") }
    await t.value
    log.add("second")
    await record(log)
    print(log.lines)
}

await run()

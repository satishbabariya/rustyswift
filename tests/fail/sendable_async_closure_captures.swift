// error: capture of 'log' with non-Sendable type 'Log' in a '@Sendable' closure
// error: class 'Log' does not conform to the 'Sendable' protocol
// not-error: 'count'
// What a `@Sendable` async closure captures must be Sendable, as for a synchronous one
// (swiftc 6 reports the same error).
final class Log { var lines: [String] = [] }
func run(_ body: @Sendable () async -> Void) async { await body() }
func go(_ log: Log, _ count: Int) async {
    await run { log.lines.append("\(count)") }
}

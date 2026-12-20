// An `@unchecked Sendable` class's `var`s keep Swift's exclusivity check: an access that overlaps
// a modification traps, as in Swift (stage 6 of the multi-threaded concurrency proposal).
// trap: Simultaneous accesses to Log.lines
final class Log: @unchecked Sendable { var lines: [String] = [] }
func add(_ xs: inout [String], _ log: Log) { xs.append("\(log.lines.count)") }
let log = Log()
log.lines.append("a")
print(log.lines)
add(&log.lines, log)
print("unreachable")

// flags: --threads 2
// error: type 'Log' does not conform to the 'Sendable' protocol
// error: capture of 'log' with non-Sendable type 'Log' in a '@Sendable' closure
// error: aborting due to 2 previous errors
// not-error: between threads
// not-error: Rc<
// In threaded mode a Sendable value may cross threads, so `T: Sendable` and a `@Sendable`
// closure are also `Send + Sync`: rustc's "`Log` cannot be sent between threads safely" is
// the one Swift error (swiftc 6 reports the same two).
final class Log { var lines: [String] = [] }
func share<T: Sendable>(_ value: T) -> T { value }
func logger(_ log: Log) -> @Sendable (String) -> Void {
    return { s in log.lines.append(s) }
}
_ = share(Log())

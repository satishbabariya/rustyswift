// `readLine()`, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's own version is in its stdlib's
// `InputStream.swift`.

/// One line from standard input without its line terminator (`\n` or `\r\n`), or `nil` at the
/// end of the input (or on a read error).
public func readLine() -> String? {
    var line = ""
    let input = std.io.stdin()
    guard let n = try? input.read_line(&line), n > 0 else {
        return nil
    }
    // `"\r\n"` is one `Character`, so one `removeLast()` drops either terminator.
    if line.hasSuffix("\n") || line.hasSuffix("\r\n") {
        line.removeLast()
    }
    return line
}

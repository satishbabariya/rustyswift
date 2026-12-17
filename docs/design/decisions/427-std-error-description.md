# #427: std errors print like Swift errors

**Decision.** A `Result` holding a Rust std error printed with Rust's `Debug` as a whole (`Ok(7)`),
because `Result`'s `SwiftDescription` needs one for the error type too. The runtime now implements
`SwiftDescription` for std's error types (`describe.rs`, `std_error_description!`):
`description` is the error's `Display` (unchanged for `print(e)` and interpolation), and
`debugDescription`, which a `Result` payload or a container element uses, is its `Debug` form:
`failure(ParseIntError { kind: InvalidDigit })`. The type name is the RustySwift path
(`std.num.ParseIntError`).

Covered: `io::Error`, `io::ErrorKind`, `ParseIntError`, `ParseFloatError`, `TryFromIntError`,
`ParseBoolError`, `Utf8Error`, `FromUtf8Error`, `ParseCharError`, `TryFromCharError`,
`fmt::Error`, `VarError`, `AddrParseError`, `SystemTimeError`, `mpsc::RecvError`,
`mpsc::TryRecvError`, `NulError`. A blanket rule for every `E: Debug` would overlap the existing
`Result` impl without specialization, so other Rust types keep the `Debug` fallback.

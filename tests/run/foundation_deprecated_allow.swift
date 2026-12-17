// The Foundation-style APIs warn through rustc's `deprecated` lint (#427), so
// `@allow(deprecated)` on a declaration silences the warning inside it, and only there.
// warning: use of deprecated method `trimmingCharacters(in:)`
// warning: --> tests/run/foundation_deprecated_allow.swift:21:19
// warning: = note: `@allow(deprecated)` on a declaration silences this warning inside it
// not-warning: foundation_deprecated_allow.swift:12
// not-warning: foundation_deprecated_allow.swift:17
// not-warning: rustyswift_rt
// not-warning: ts_format

@allow(deprecated)
func legacy(_ s: String) -> String { s.trimmingCharacters(in: .whitespaces) }

struct Report {
    var title: String
    @allow(deprecated)
    func line() -> String { String(format: "%-6s|", title) }
}

print(legacy("  a  "), Report(title: "ab").line())
print("[" + " b ".trimmingCharacters(in: .whitespaces) + "]")
// the std replacement does not warn
print("[" + " c ".trim() + "]")

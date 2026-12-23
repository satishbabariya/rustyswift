// error: closure containing control flow statement cannot be used with result builder 'Lines'
// error: struct 'Lines' declared here
@resultBuilder
struct Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
let ok = true
print(lines {
    "a"
    guard ok else { fatalError() }
    "b"
})

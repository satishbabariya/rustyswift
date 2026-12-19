// error: closure containing control flow statement cannot be used with result builder 'Lines'
// error: add 'buildOptional(_:)' to the result builder 'Lines' to add support for 'if' statements without an 'else'
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
let ok = true
print(lines {
    "a"
    if ok {
        "b"
    }
})

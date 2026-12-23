// error: closure containing control flow statement cannot be used with result builder 'Lines'
// error: add 'buildEither(first:)' and 'buildEither(second:)' to the result builder 'Lines' to add support for 'if'-'else' and 'switch'
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
    static func buildOptional(_ s: [String]?) -> String { s?.joined() ?? "" }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
let n = 2
print(lines {
    if n == 1 {
        "one"
    } else {
        "many"
    }
})

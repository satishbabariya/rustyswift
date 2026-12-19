// error: closure containing control flow statement cannot be used with result builder 'Lines'
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: [String]...) -> [String] { parts.flatMap { $0 } }
    static func buildExpression(_ s: String) -> [String] { [s] }
    static func buildArray(_ c: [[String]]) -> [String] { c.flatMap { $0 } }
}
@Lines func lines(_ xs: [String]) -> [String] {
    for x in xs {
        x
        break
    }
}
print(lines(["a"]))

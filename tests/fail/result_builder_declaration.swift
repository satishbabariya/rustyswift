// error: closure containing a declaration cannot be used with result builder 'Lines'
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
print(lines {
    func helper() -> String { "x" }
    helper()
})

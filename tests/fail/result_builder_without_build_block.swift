// error: result builder must provide at least one static 'buildBlock' method, or both 'buildPartialBlock(first:)' and 'buildPartialBlock(accumulated:next:)'
@resultBuilder
enum Lines {
    static func buildExpression(_ s: String) -> [String] { [s] }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
print(lines { "a" })

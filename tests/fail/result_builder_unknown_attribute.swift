// error: struct 'Lines' cannot be used as an attribute
struct Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
func lines(@Lines _ f: () -> [String]) -> [String] { f() }
print(lines { "a" })

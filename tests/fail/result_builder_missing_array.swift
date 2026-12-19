// error: closure containing control flow statement cannot be used with result builder 'Lines'
// error: add 'buildArray(_:)' to the result builder 'Lines' to add support for 'for'..'in' loops
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}
struct Doc {
    var names: [String]
    @Lines var lines: [String] {
        "names:"
        for n in names {
            n
        }
    }
}
print(Doc(names: ["a"]).lines)

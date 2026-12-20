// A protocol extension's generic members on `any P` values
protocol Writer {
    var name: String { get }
    func write(_ text: String) -> String
}

extension Writer {
    func write<T: CustomStringConvertible>(value: T) -> String { write(value.description) }
    func writeAll<S: Sequence>(_ values: S) -> [String] where S.Element: CustomStringConvertible {
        values.map { write(value: $0) }
    }
}

struct Upper: Writer {
    var name: String { "upper" }
    func write(_ text: String) -> String { text.uppercased() }
}

final class Tagged: Writer {
    let tag: String
    init(tag: String) { self.tag = tag }
    var name: String { "tagged" }
    func write(_ text: String) -> String { "<\(tag)>\(text)</\(tag)>" }
}

let writers: [any Writer] = [Upper(), Tagged(tag: "b")]
for w in writers {
    print(w.name, w.write(value: 42), w.write(value: true), w.writeAll(["x", "y"]))
}
let u = Upper()
print(u.writeAll([1.5, 2.5]), Tagged(tag: "i").write(value: "hi"))

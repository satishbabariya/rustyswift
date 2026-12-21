final class Document: CustomStringConvertible {
    var title = "Untitled"
    var lines: [String] = []
    var zoom = 100
    var description: String { "\(title) [\(lines.joined(separator: "|"))] @\(zoom)%" }
}

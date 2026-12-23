// `extension StringProtocol` / `extension Substring` members, used on strings and slices.
extension StringProtocol {
    var isBlank: Bool { allSatisfy { $0 == " " } }
    func words() -> [String] { split(separator: " ").map { String($0) } }
}

extension Substring {
    var shout: String { uppercased() + "!" }
}

let line = "  select name from users  "
print(line.isBlank, "   ".isBlank)
print(line.words())
let parts = line.split(separator: " ")
print(parts[0].shout, parts[1].words())

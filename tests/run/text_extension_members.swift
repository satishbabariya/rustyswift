// An extension of Substring, of String and of StringProtocol declaring members of one name:
// Swift calls the receiver's static type's member (a Substring is a String in the lowering).
extension StringProtocol {
    var kind: String { "text" }
    func tag(_ n: Int) -> String { "proto\(n)" }
    func words() -> Int { split(separator: " ").count }
    var report: String { "proto sees \(kind)" }
}
extension Substring {
    var kind: String { "substring" }
    func tag(_ n: Int) -> String { "sub\(n)" }
    var report2: String { "sub sees \(self.kind)" }
}
extension String {
    var kind: String { "string" }
    var report3: String { "string sees \(kind)" }
}
let line = "alpha beta gamma"
let parts = line.split(separator: " ")
let s: Substring = parts[1]
print(line.kind, parts[0].kind, s.kind, "lit".kind)
print(line.tag(1), s.tag(2), parts[2].tag(3))
print(line.prefix(3).kind, line.dropFirst().tag(4))
print(line.words(), s.words())
for p in parts { print(p.kind, terminator: " ") }
print()
print(line.report, s.report)
print(s.report2, line.report3)

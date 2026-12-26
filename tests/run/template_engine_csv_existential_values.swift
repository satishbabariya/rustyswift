struct Template {
    let parts: [Part]
    enum Part { case text(String), variable(String, default: String?) }
    init(_ s: String) {
        var parts: [Part] = []
        var rest = Substring(s)
        while let open = rest.firstRange(of: "{{") {
            if open.lowerBound > rest.startIndex { parts.append(.text(String(rest[..<open.lowerBound]))) }
            let after = rest[open.upperBound...]
            guard let close = after.firstRange(of: "}}") else { parts.append(.text(String(rest[open.lowerBound...]))); rest = ""; break }
            let inner = after[..<close.lowerBound]
            let pieces = inner.split(separator: "|", maxSplits: 1).map { String($0).trimmed }
            parts.append(.variable(pieces[0], default: pieces.count > 1 ? pieces[1] : nil))
            rest = after[close.upperBound...]
        }
        if !rest.isEmpty { parts.append(.text(String(rest))) }
        self.parts = parts
    }
    func render(_ vars: [String: CustomStringConvertible]) -> String {
        parts.map { p -> String in
            switch p {
            case .text(let t): return t
            case let .variable(n, d): return vars[n]?.description ?? d ?? "<\(n)?>"
            }
        }.joined()
    }
    var variables: [String] {
        parts.compactMap { if case .variable(let n, _) = $0 { return n } else { return nil } }
    }
}
extension String {
    var trimmed: String { String(drop(while: { $0 == " " }).reversed().drop(while: { $0 == " " }).reversed()) }
}
let t = Template("Hello {{ name }}, you have {{count}} new {{ thing | messages }}{{x")
print(t.variables)
print(t.render(["name": "Ana", "count": 3]))
print(t.render(["name": "Bo", "count": 1, "thing": "alert"]))
let csv = """
name,age,city
Ana,31,Lisbon
Bo,,Oslo
Cy,27,
"""
let rows = csv.split(separator: "\n").map { $0.split(separator: ",", omittingEmptySubsequences: false).map(String.init) }
let header = rows[0]
let records = rows.dropFirst().map { Dictionary(uniqueKeysWithValues: zip(header, $0)) }
for r in records { print(r["name"]!, Int(r["age"] ?? "") ?? -1, r["city"].flatMap { $0.isEmpty ? nil : $0 } ?? "unknown") }
let ages = records.compactMap { Int($0["age"]!) }
print(ages.reduce(0, +) / max(ages.count, 1))
let word = "Mississippi"
var runs: [(Character, Int)] = []
for c in word { if let last = runs.last, last.0 == c { runs[runs.count - 1].1 += 1 } else { runs.append((c, 1)) } }
print(runs.map { "\($0.0)\($0.1)" }.joined())
let vowels: Set<Character> = ["a", "e", "i", "o", "u"]
print(word.lowercased().filter { vowels.contains($0) }.count, String(word.lowercased().sorted()), Set(word).count)
print(word.replacing("ss", with: "SS"))
let nums = [1, 2, 3]
print(nums.compactMap { x in if x > 1 { return x * 2 } else { return nil } })
print(nums.compactMap { x -> String? in if x > 1 { return "\(x)" } ; return nil })
print(nums.compactMap { if $0 > 2 { return $0 } else { return nil } })
let ys: [Int] = nums.compactMap { x in
    guard x != 2 else { return nil }
    return x
}
print(ys)
protocol Shape { var area: Double { get } }
struct Sq: Shape { var s: Double; var area: Double { s * s } }
struct Ci: Shape { var r: Double; var area: Double { 3 * r * r } }
func show(_ d: [String: any Shape]) { for k in d.keys.sorted() { print(k, d[k]!.area) } }
show(["a": Sq(s: 2), "b": Ci(r: 1)])
let dd: [String: any Shape] = ["x": Sq(s: 1)]
show(dd)
func desc(_ d: [String: CustomStringConvertible]) -> String { d.keys.sorted().map { "\($0)=\(d[$0]!)" }.joined(separator: ",") }
print(desc(["n": 3, "s": "hi", "b": true]))
let arr2: [CustomStringConvertible] = [1, "a", 2.5]
print(arr2.map(\.description))

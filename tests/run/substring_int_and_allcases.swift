let s = "12ms"
let a: [Int] = ["5ms", "x", "7ms"].compactMap { w -> Int? in
    return Int(w.dropLast(2))
}
print(a)
func f(_ w: String) -> Int? { return Int(w.dropLast(2)) }
print(f(s) ?? -1)
func g(_ w: Substring) -> Int? { Int(w) }
print(g("44") ?? -1)
enum Level: String, CaseIterable, Comparable {
    case debug, info, warning
    static let order = ["debug", "info", "warning"]
    static func < (a: Level, b: Level) -> Bool { allCases.firstIndex(of: a)! < allCases.firstIndex(of: b)! }
    static func rank(_ l: Level) -> Int { order.firstIndex(of: l.rawValue)! + allCases.count }
}
print(Level.debug < .warning, Level.rank(.info))

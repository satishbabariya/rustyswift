struct V<T: Numeric>: CustomStringConvertible { var x: T
    static func * (lhs: V, rhs: T) -> V { V(x: lhs.x * rhs) }
    static var zero: V { V(x: T.zero) }
    var description: String { "V(\(x))" } }
let vs = [V(x: 1.5), V(x: 2.0)]
let a: V<Double> = vs.reduce(.zero) { V(x: $0.x + $1.x) } * 2
print(a)
extension Collection { func chunked(_ n: Int) -> [SubSequence] { var out: [SubSequence] = []; var i = startIndex
    while i != endIndex { let j = index(i, offsetBy: n, limitedBy: endIndex) ?? endIndex; out.append(self[i..<j]); i = j }; return out } }
let chars: [Character] = ["a", "b", "c"]
print(chars.chunked(2)[0], "abc".chunked(2)[0])

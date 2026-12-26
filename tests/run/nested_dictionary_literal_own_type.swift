enum J: ExpressibleByIntegerLiteral, ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral, CustomStringConvertible {
    case num(Int), arr([J]), obj([String: J])
    init(integerLiteral v: Int) { self = .num(v) }
    init(arrayLiteral xs: J...) { self = .arr(xs) }
    init(dictionaryLiteral kvs: (String, J)...) { self = .obj(Dictionary(uniqueKeysWithValues: kvs)) }
    var description: String { switch self { case .num(let n): "\(n)"; case .arr(let a): "\(a)"; case .obj(let d): "\(d.count)" } }
}
let a: J = ["k": [3]]
let b: J = ["k": [[1, 2], [3]]]
let c: J = ["m": ["k": [[3]]]]
let d: J = ["m": ["k": 1, "n": [[3], [4]]]]
print(a, b, c, d)

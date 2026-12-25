struct Scaler { let k: Int; func apply(_ x: Int) -> Int { x * k }; func both(_ a: Int, _ b: Int) -> Int { a + b * k } }
final class Log { var lines: [String] = []; func add(_ s: String) { lines.append(s) } }
let s = Scaler(k: 3); let log = Log()
print([1, 2, 3].map(s.apply), [(1, 2)].map { s.both($0, $1) })
["a", "b"].forEach(log.add); print(log.lines)
let f: (Int) -> Int = s.apply; print(f(5))
print([4, 5].reduce(0, s.both))
var s2 = Scaler(k: 1); let g: (Int) -> Int = s2.apply; s2 = Scaler(k: 10); print(g(2), s2.apply(2))
let adder: (String) -> Void = log.add; adder("c"); print(log.lines)

struct Scaler { let k: Int; func apply(_ x: Int) -> Int { x * k } }
let d: [String: Int] = ["a": 2]
let r = d.map { ($0, [0].map { $0 }.count + $1) }
print(r)
struct Holder { var s = Scaler(k: 2) }
let h = Holder()
print([1, 2].map(h.s.apply))

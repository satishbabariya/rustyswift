let ns = ["1", "x"].map(Int.init)
let n: Int? = ns[0]
print(ns, n as Any)
struct V { let v: Int; init?(_ s: String) { guard let i = Int(s) else { return nil }; v = i } }
let vs = ["3", "q"].map(V.init)
print(vs.count, vs[0]?.v as Any, vs[1] == nil)

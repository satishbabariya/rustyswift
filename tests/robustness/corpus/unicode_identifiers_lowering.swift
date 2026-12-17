// unicode_identifiers.swift with every line that has a syntax error removed, so the rest reaches the lowering
let café = 1
let λ = 2
let 日本 = 3
let ÿ = 4
let `let` = 5
let `fn` = 6
let `self_` = 7
func ƒ(_ x: Int) -> Int { x + λ }
struct Ünï { var ñ: Int }
enum Ωmega { case α, β(Int) }
let u = Ünï(ñ: café)
print(ƒ(日本), u.ñ, ÿ, `let`, `fn`, Ωmega.α)

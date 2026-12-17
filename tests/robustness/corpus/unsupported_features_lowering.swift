// unsupported_features.swift with every line that has a syntax error removed, so the rest reaches the lowering
let c = C()
defer { print(1) }
let o: Int? = 1
print(o?.description ?? "")
print(1)

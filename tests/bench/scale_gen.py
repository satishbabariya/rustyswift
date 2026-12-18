# Generates a synthetic multi-file module for tests/bench/scale.sh.
import sys, os
# usage: scale_gen.py outdir nfiles [lib]  -> each file ~ 310 lines; with `lib`, a library whose
# public `runAll()` runs everything instead of a main.swift
out, n = sys.argv[1], int(sys.argv[2])
lib = len(sys.argv) > 3 and sys.argv[3] == "lib"
os.makedirs(out, exist_ok=True)
for i in range(n):
    L = []
    L.append(f"protocol Shape{i} {{\n    func area() -> Int\n    func name() -> String\n}}\n")
    for j in range(6):
        t = f"S{i}_{j}"
        L.append(f"""struct {t}: Shape{i} {{
    var w: Int
    var h: Int
    var label: String
    func area() -> Int {{ w * h + {j} }}
    func name() -> String {{ "{t}:" + label }}
    mutating func grow(by d: Int) {{
        w += d
        h += d
    }}
}}

extension {t} {{
    func scaled(_ k: Int) -> {t} {{
        {t}(w: w * k, h: h * k, label: label)
    }}
    var perimeter: Int {{ 2 * (w + h) }}
}}
""")
    L.append(f"""enum Kind{i} {{
    case a
    case b(Int)
    case c(String, Int)
    func weight() -> Int {{
        switch self {{
        case .a: return 1
        case .b(let x): return x
        case .c(_, let y): return y * 2
        }}
    }}
}}

class Counter{i} {{
    var count: Int = 0
    func bump() {{ count += 1 }}
}}

func total{i}<T: Shape{i}>(_ xs: [T]) -> Int {{
    var t = 0
    for x in borrow xs {{
        t += x.area()
    }}
    return t
}}
""")
    for j in range(8):
        L.append(f"""func work{i}_{j}(_ n: Int) -> Int {{
    var acc = 0
    var s = S{i}_{j%6}(w: n, h: {j}, label: "x")
    s.grow(by: 1)
    let ks: [Kind{i}] = [.a, .b(n), .c("k", {j})]
    for k in borrow ks {{
        acc += k.weight()
    }}
    if acc > 100 {{
        acc = acc % 100
    }} else {{
        acc += s.scaled(2).perimeter
    }}
    let words = ["a", "b", "c"]
    for w in borrow words {{
        acc += w.count
    }}
    return acc + total{i}([s])
}}
""")
    # top-level globals each file declares and uses (a pass once searched every declaration
    # for every global: quadratic in the module)
    L.append(f"let base{i} = {i}\nvar runs{i} = 0\n")
    L.append(f"func run{i}() -> Int {{\n    let c = Counter{i}()\n    c.bump()\n    runs{i} += 1\n    return " + " + ".join(f"work{i}_{j}({i})" for j in range(8)) + f" + c.count + base{i} * runs{i}\n}}\n")
    open(f"{out}/f{i}.swift","w").write("\n".join(L))
calls = "\n".join(f"    sum += run{i}()" for i in range(n))
# (a directory generated in the other mode loses that mode's entry file)
import os
stale = f"{out}/main.swift" if lib else f"{out}/api.swift"
if os.path.exists(stale):
    os.remove(stale)
if lib:
    open(f"{out}/api.swift","w").write(f"public func runAll() -> Int {{\n    var sum = 0\n{calls}\n    return sum\n}}\n")
else:
    open(f"{out}/main.swift","w").write(f"var sum = 0\n{calls}\nprint(sum)\n")

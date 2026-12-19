# Generates a package graph for tests/bench/graph.sh: `npkgs` library packages of `nfiles`
# synthetic files each (scale_gen.py, ~310 lines per file) and an `App` that uses them.
# Package k depends on k-1, k-2 and k//2 (those that exist and differ), so the graph is deep
# (a chain through every package) and wide (several packages build at once).
# usage: graph_gen.py outdir npkgs nfiles
import os, subprocess, sys
out, n, files = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
here = os.path.dirname(os.path.abspath(__file__))
os.makedirs(out, exist_ok=True)

def deps(k):
    return sorted({d for d in (k - 1, k - 2, k // 2) if 0 <= d < k})

for k in range(n):
    name = f"P{k}"
    src = f"{out}/{name}/src"
    subprocess.run([sys.executable, f"{here}/scale_gen.py", src, str(files), "lib"], check=True)
    ds = deps(k)
    toml = f'[package]\nname = "{name}"\ntype = "lib"\n'
    if ds:
        toml += "\n[dependencies]\n" + "".join(f'P{d} = {{ path = "../P{d}" }}\n' for d in ds)
    open(f"{out}/{name}/rustyswift.toml", "w").write(toml)
    imports = "".join(f"import P{d}\n" for d in ds)
    uses = "".join(f" + P{d}.marker{d}" for d in ds)
    open(f"{src}/graph.swift", "w").write(f"{imports}\npublic let marker{k} = {k}\n\npublic func touch{k}() -> Int {{\n    marker{k}{uses}\n}}\n")

app = f"{out}/App"
os.makedirs(f"{app}/src", exist_ok=True)
last = list(range(max(0, n - 3), n))
toml = '[package]\nname = "App"\ntype = "bin"\n\n[dependencies]\n' + "".join(f'P{k} = {{ path = "../P{k}" }}\n' for k in last)
open(f"{app}/rustyswift.toml", "w").write(toml)
main = "".join(f"import P{k}\n" for k in last) + "\nvar sum = 0\n" + "".join(f"sum += P{k}.touch{k}()\n" for k in last) + f"sum += P{last[-1]}.runAll() % 7\nprint(sum)\n"
open(f"{app}/src/main.swift", "w").write(main)

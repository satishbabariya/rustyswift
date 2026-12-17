// Top-level variables shared across files (#220): `hits` is eager (main.swift's top-level
// code runs its declaration); `registry` is lazy (another file's global is initialized on
// first use).
var hits = 0

func hit() { hits += 1 }

print("start")
register("lion")
hit()
register("tiger")
hit()
print(registry, hits, registryCount())

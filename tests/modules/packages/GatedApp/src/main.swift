#if canImport(Gated)
import Gated
#endif

let g = Gate(name: "front")
print(g.describe())
#if DEBUG
print(g.checks)
#endif
#if canImport(NotADependency)
print("never")
#else
print("no NotADependency")
#endif
print(platformKnown())

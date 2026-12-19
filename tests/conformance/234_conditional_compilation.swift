// Conditional compilation: #if / #elseif / #else / #endif around declarations, members,
// statements, switch cases and postfix member accesses.

#if os(Linux) || os(macOS) || os(Windows)
let knownOS = true
#else
let knownOS = false
#endif

#if arch(x86_64) || arch(arm64)
let commonArch = true
#elseif arch(i386) || arch(arm)
let commonArch = false
#else
let commonArch = false
#endif

struct Counter {
    var value = 0
    #if NOT_SET
    var unused: Undefined
    mutating func bump() { value += "one" }
    #else
    mutating func bump() { value += 1 }
    #endif
}

enum Kind {
    case small
    #if compiler(>=6.0)
    case large
    #endif
}

func name(_ k: Kind) -> String {
    switch k {
    case .small:
        return "small"
    #if compiler(>=6.0)
    case .large:
        return "large"
    #endif
    }
}

func pick(_ n: Int) -> String {
    switch n {
    case 0:
        return "zero"
    #if NOT_SET
    case 1:
        return undefined
    #endif
    default:
        #if swift(>=5.9) && swift(<6)
        return "Swift 5 mode"
        #else
        return "other mode"
        #endif
    }
}

#if canImport(Swift) && !canImport(NoSuchModuleAnywhere)
let imports = "Swift yes, NoSuchModuleAnywhere no"
#endif

#if !targetEnvironment(simulator) && _endian(little) && hasAttribute(discardableResult)
let target = "not a simulator, little-endian"
#else
let target = "other target"
#endif

#if true
  #if false
let nested = "inner false"
  #elseif !NOT_SET && (true || NOT_SET)
let nested = "inner elseif"
  #endif
#endif

let values = [3, 1, 2]
    #if compiler(>=5.5)
    .sorted()
    #endif
    .map { $0 * 2 }

var c = Counter()
c.bump()
c.bump()
#if NOT_SET
c.bump(by: "never")
#endif
print(knownOS, commonArch)
print(c.value)
print(name(.small), name(.large))
print(pick(0), pick(5))
print(imports)
print(target)
print(nested)
print(values)

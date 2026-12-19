// flags: -D FEATURE_X
// Conditional compilation: `#if` / `#elseif` / `#else` / `#endif` around declarations,
// statements, switch cases and postfix member accesses, evaluated for the target being built.

#if os(Linux)
let platform = "Linux"
#elseif os(macOS)
let platform = "macOS"
#elseif os(Windows)
let platform = "Windows"
#else
let platform = "another OS"
#endif

#if arch(x86_64)
let cpu = "x86_64"
#elseif arch(arm64)
let cpu = "arm64"
#else
let cpu = "another CPU"
#endif

// `DEBUG` is set in a debug build (no `-O`), as `rustyswift build` and `rustyswift run` make
#if DEBUG
let build = "debug"
#else
let build = "release"
#endif

struct Settings {
    var name: String
    #if FEATURE_X
    var extra: Int = 42
    #else
    var extra: String = "off"
    #endif

    #if NOT_SET
    func describe() -> String { undefinedFunction(name) }
    #else
    func describe() -> String { "\(name): \(extra)" }
    #endif
}

protocol Shape {
    var area: Double { get }
    #if FEATURE_X
    var label: String { get }
    #endif
}

struct Square: Shape {
    var side: Double
    var area: Double { side * side }
    var label: String { "square" }
}

extension Square {
    #if os(Linux) || os(macOS)
    func unixy() -> Bool { true }
    #else
    func unixy() -> Bool { false }
    #endif
}

enum Token {
    case word(String)
    #if FEATURE_X
    case number(Int)
    #endif
    case end
}

func show(_ t: Token) -> String {
    switch t {
    case .word(let w):
        return "word \(w)"
    #if FEATURE_X
    case .number(let n):
        return "number \(n)"
    #endif
    case .end:
        return "end"
    }
}

func classify(_ n: Int) -> String {
    switch n {
    case 0:
        return "zero"
    #if NOT_SET
    case 1:
        return "one"
    #elseif FEATURE_X
    case 1, 2:
        return "small"
    #endif
    default:
        #if DEBUG
        return "other (checked)"
        #else
        return "other"
        #endif
    }
}

// an inactive branch is parsed but not type-checked
#if NOT_SET
let broken: Int = "not an Int"
func alsoBroken() -> String { return 1 + true }
#endif

// nested blocks, and `!`, `&&`, `||`, parentheses, `true`, `false`
#if os(Linux) || os(macOS) || os(Windows)
  #if !NOT_SET && (FEATURE_X || false)
let nested = "outer and inner"
  #else
let nested = "outer only"
  #endif
#else
let nested = "neither"
#endif

// `canImport`: Rust's standard crates (and their paths) are there; a missing crate is not
#if canImport(std.collections) && !canImport(NoSuchCrate)
let imports = "std yes, NoSuchCrate no"
#else
let imports = "wrong"
#endif

#if compiler(>=6.0) && swift(>=5.9) && swift(<6) && !compiler(<5)
let versions = "Swift 5 language mode, compiler 6"
#endif

#if _endian(little) || _endian(big)
let endian = "known endianness"
#endif

#if _pointerBitWidth(_64) || _pointerBitWidth(_32)
let width = "known pointer width"
#endif

#if !targetEnvironment(simulator) && !targetEnvironment(macCatalyst) && hasAttribute(discardableResult) && !hasFeature(NoSuchFeature)
let env = "no simulator"
#endif

// postfix member accesses (Swift 5.5)
let sorted = [3, 1, 2]
    #if FEATURE_X
    .sorted()
    #else
    .reversed()
    #endif
    .map { $0 * 10 }

func local() -> Int {
    #if FEATURE_X
    let v = 1
    #else
    let v = "one"
    #endif
    var total = v
    #if DEBUG
    total += 100
    #endif
    return total
}

let s = Settings(name: "s")
print(platform == "Linux" || platform == "macOS" || platform == "Windows" || platform == "another OS")
print(cpu.isEmpty ? "no cpu" : "cpu ok", build)
print(s.describe())
print(Square(side: 2).area, Square(side: 2).label, Square(side: 2).unixy())
print(show(.word("hi")), show(.number(7)), show(.end))
print(classify(0), classify(2), classify(9))
print(nested)
print(imports)
print(versions)
print(endian, width, env)
print(sorted)
print(local())

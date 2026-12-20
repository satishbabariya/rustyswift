// Which description `print`, interpolation, `String(describing:)` and `debugPrint` use:
// `CustomStringConvertible` before reflection, and `CustomDebugStringConvertible` first for
// `debugPrint` and for elements and payloads, also through generic constraints and inside a
// `Result` whose failure type is `Never`.
struct Celsius: CustomStringConvertible, CustomDebugStringConvertible {
    var degrees: Double
    var description: String { "\(degrees)°C" }
    var debugDescription: String { "Celsius(\(degrees))" }
}
struct Tag: CustomStringConvertible {
    var name: String
    var description: String { "#\(name)" }
}
struct Plain {
    var x: Int
}
struct Verbose: CustomDebugStringConvertible {
    var id: Int
    var debugDescription: String { "Verbose#\(id)" }
}

func show<T: CustomStringConvertible & CustomDebugStringConvertible>(_ t: T) {
    print(t)
    debugPrint(t)
    print("\(t)")
    print(String(describing: t))
}
func showPlain<T: CustomStringConvertible>(_ t: T) {
    print(t)
    debugPrint(t)
}
func showDebug<T: CustomDebugStringConvertible>(_ t: T) {
    print(t)
    debugPrint(t)
}

let c = Celsius(degrees: 21.5)
print(c)
debugPrint(c)
print([c], Optional(c))
debugPrint([c])
show(c)
showPlain(c)
showDebug(c)
let t = Tag(name: "swift")
print(t, [t], Optional(t))
debugPrint(t)
showPlain(t)
let v = Verbose(id: 7)
print(v, [v])
debugPrint(v)
showDebug(v)
let p = Plain(x: 1)
print(p, [p])
debugPrint(p)
let r: Result<Celsius, Never> = .success(c)
print(r)
let d: [String: Tag] = ["k": t]
print(d)
debugPrint(d)
print("\(c) and \(t) and \(v)")

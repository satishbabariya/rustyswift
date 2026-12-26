@propertyWrapper struct Clamped<V: Comparable> { var wrappedValue: V { didSet { wrappedValue = min(max(wrappedValue, range.lowerBound), range.upperBound) } }
    let range: ClosedRange<V>
    init(wrappedValue: V, _ range: ClosedRange<V>) { self.range = range; self.wrappedValue = min(max(wrappedValue, range.lowerBound), range.upperBound) } }
@propertyWrapper struct Logged<V> { private var v: V; var log: [String] = []
    var wrappedValue: V { get { v } set { log.append("set \(newValue)"); v = newValue } }
    var projectedValue: [String] { log }
    init(wrappedValue: V) { v = wrappedValue } }
struct Settings { @Clamped(0...100) var volume = 50; @Logged var name = "x" }
var s = Settings(); s.volume = 150; s.name = "a"; s.name = "b"
print(s.volume, s.name, s.$name)
s.volume = -5; print(s.volume)
struct Config: CustomStringConvertible { var values: [String: String] = [:]
    subscript<T: LosslessStringConvertible>(key: String, default d: T) -> T { values[key].flatMap(T.init) ?? d }
    var description: String { values.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: ";") } }
let cfg = Config(values: ["port": "8080", "debug": "true", "ratio": "x"])
print(cfg["port", default: 0] + 1, cfg["debug", default: false], cfg["ratio", default: 1.5], cfg)

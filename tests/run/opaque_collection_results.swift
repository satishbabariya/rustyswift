// A `some Collection<T>` result has the collection API (`count`, `first`, subscripts by its
// indices), iterates, converts with `Array(_:)` and passes on as a `some Sequence<T>`; on a
// generic sequence `map` is Swift's even when a type of the program has its own `map`.
struct Box<T> {
    var value: T
    func map<U>(_ f: (T) -> U) -> Box<U> { Box<U>(value: f(value)) }
}

func words(in text: String) -> some Collection<String> {
    text.split(separator: " ").map(String.init)
}

func shout(_ xs: some Sequence<String>) -> String {
    xs.map { $0.uppercased() }.joined(separator: " ")
}

func lengths<S: Sequence>(_ xs: S) -> [Int] where S.Element == String { xs.map { $0.count } }

let ws = words(in: "the quick fox")
print(ws.count, ws.first!, ws.isEmpty, Array(ws), shout(ws))
for w in ws { print(w) }
print(ws.map { $0.count }, ws[ws.startIndex], ws.contains("fox"), lengths(ws))
print(Box(value: 2).map { $0 * 3 }.value)

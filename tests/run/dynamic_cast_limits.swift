// The casts rustyswift cannot answer from the value: a conditional conformance, a generic
// class, a value of a generic parameter type, and an `Any` made from one. Each is warned
// about; the cast answers from the non-generic types that conform.
protocol Tagged {
    func tag() -> Int
}

protocol Named {
    var name: String { get }
}

struct Box<T>: Named {
    var v: T
    var name: String { "box" }
}

// warning: a cast to 'Tagged' does not see conditional conformances ('Box')
extension Box: Tagged where T: Equatable {
    func tag() -> Int { 1 }
}

// warning: a cast to 'Named' does not see the conformance of generic classes ('Cell')
class Cell<T>: Named {
    var value: T
    init(_ value: T) { self.value = value }
    var name: String { "cell" }
}

struct Plain: Named, Tagged {
    var name: String { "plain" }
    func tag() -> Int { 2 }
}

let values: [Any] = [Plain(), Box(v: 1)]
// (Swift: true, true; here `Box<Int>` is not seen to be `Tagged`)
for v in values {
    print(v is any Tagged)
}

// warning: a cast of a value of generic type 'T' to 'Named' does not see the conformance of generic types ('Box')
func isNamed<T>(_ v: T) -> Bool { v is any Named }
print(isNamed(Plain()), isNamed(5), isNamed(Box(v: 1)))  // (Swift: true false true)

// warning: an 'Any' made from a value of generic type 'T' does not carry the conformance of generic types ('Box') to casts
func erase<T>(_ v: T) -> Any { v }
print(erase(Plain()) is any Named, erase(Box(v: 2)) is any Named)  // (Swift: true true)
print(Cell(1).name)

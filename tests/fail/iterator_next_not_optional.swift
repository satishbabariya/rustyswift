// error: type 'Ones' does not conform to protocol 'IteratorProtocol'
struct Ones: IteratorProtocol {
    mutating func next() -> Int { 1 }
}

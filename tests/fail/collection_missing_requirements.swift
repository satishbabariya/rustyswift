// error: type 'Half' does not conform to protocol 'Collection'
// error: type 'OneWay' does not conform to protocol 'BidirectionalCollection'
// error: type 'Frozen' does not conform to protocol 'MutableCollection'
// error: type 'Fixed' does not conform to protocol 'RangeReplaceableCollection'
// error: type 'Unbuilt' does not conform to protocol 'RangeReplaceableCollection'
struct Half: Collection {
    var startIndex: Int { 0 }
    var endIndex: Int { 2 }
    subscript(i: Int) -> Int { i }
}

struct OneWay: BidirectionalCollection {
    var startIndex: Int { 0 }
    var endIndex: Int { 2 }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { i }
}

struct Frozen: MutableCollection {
    var startIndex: Int { 0 }
    var endIndex: Int { 2 }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { i }
}

struct Fixed: RangeReplaceableCollection {
    init() {}
    var startIndex: Int { 0 }
    var endIndex: Int { 2 }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { i }
}

struct Unbuilt: RangeReplaceableCollection {
    var n: Int
    var startIndex: Int { 0 }
    var endIndex: Int { n }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { i }
    mutating func replaceSubrange(_ r: Range<Int>, with xs: [Int]) {}
}

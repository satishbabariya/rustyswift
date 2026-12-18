struct Token {
    var name: String
}

struct HashMap {
    var size = 0
    mutating func put(_ key: String) {
        size += key.count
    }
}

func max(_ a: Int, _ b: Int) -> Int {
    a * 100 + b
}

enum Limits {
    static let top = 99
}

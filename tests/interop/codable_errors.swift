// What `Codable` through serde does not support: Swift-style errors at the declarations.
// error: custom `encode(to:)` of 'Custom' is not supported: rustyswift synthesizes `Encodable` with serde
// error: custom `init(from:)` of 'Custom' is not supported: rustyswift synthesizes `Decodable` with serde
// error: type 'Keys' does not conform to protocol 'Decodable'
// error: CodingKey case 'nickname' does not match any stored properties
// error: cannot automatically synthesize 'Decodable' because 'age' does not have a matching CodingKey and does not have a default value
// error: class 'Account' cannot conform to 'Codable' in rustyswift yet
// error: `CodingKeys` of an enum are not supported
// error: `CodingKeys` with `Int` raw values are not supported
// error: type 'Holder' does not conform to protocol 'Encodable'
// error: cannot automatically synthesize 'Encodable' because 'Plain' does not conform to 'Encodable'
// not-error: panicked
import serde_json

struct Custom: Codable {
    var x: Int
    func encode(to encoder: Encoder) throws {}
    init(from decoder: Decoder) throws { x = 0 }
}

struct Keys: Codable {
    var name: String
    var age: Int
    enum CodingKeys: String, CodingKey {
        case name
        case nickname
    }
}

class Account: Codable {
    var id = 0
}

enum Mode: Codable {
    case on(level: Int)
    case off
    enum CodingKeys: String, CodingKey {
        case on, off
    }
}

struct Numbered: Codable {
    var a: Int
    enum CodingKeys: Int, CodingKey {
        case a = 1
    }
}
struct Plain {
    var v: Int
}

struct Holder: Codable {
    var items: [Plain]
}
print("unreachable")

// Static requirements and `async` initializer requirements met by the classes of a hierarchy:
// overridden `class var`s and `class func`s, a superclass's `static let`, and an
// `async throws` initializer, through generics, `any P` and `any P.Type`.

struct DecodeError: Error, CustomStringConvertible {
    let input: String
    var description: String { "cannot decode '\(input)'" }
}

protocol Codec {
    static var name: String { get }
    static var version: Int { get }
    static func header(for size: Int) -> String
    init(decoding text: String) async throws
    var payload: [Int] { get }
}

extension Codec {
    func summary() -> String { "\(Self.name) v\(Self.version): \(payload)" }
}

class TextCodec: Codec {
    class var name: String { "text" }
    static let version = 1
    class func header(for size: Int) -> String { "\(name)/\(size)" }
    let payload: [Int]
    required init(decoding text: String) async throws {
        var out: [Int] = []
        for part in text.split(separator: " ") {
            guard let n = Int(part) else { throw DecodeError(input: String(part)) }
            out.append(n)
        }
        payload = out
    }
}

class HexCodec: TextCodec {
    override class var name: String { "hex" }
    override class func header(for size: Int) -> String { "0x" + String(size, radix: 16) }
}

final class StrictHexCodec: HexCodec {
    override class var name: String { "strict-hex" }
}

func describe<C: Codec>(_ c: C.Type, _ size: Int) -> String {
    "\(C.name) \(C.version) \(C.header(for: size))"
}

func decode<C: Codec>(_ c: C.Type, _ text: String) async -> String {
    do {
        return try await C(decoding: text).summary()
    } catch {
        return "error: \(error)"
    }
}

print(describe(TextCodec.self, 255), describe(HexCodec.self, 255), describe(StrictHexCodec.self, 16))
print(await decode(TextCodec.self, "1 2 3"))
print(await decode(StrictHexCodec.self, "4 5"))
print(await decode(HexCodec.self, "4 x"))

let registry: [any Codec.Type] = [TextCodec.self, HexCodec.self, StrictHexCodec.self]
var decoded: [any Codec] = []
for codec in registry {
    print(codec, codec.name, codec.header(for: 32))
    if let value = try? await codec.init(decoding: "\(codec.version) 7") {
        decoded.append(value)
    }
}
for value in decoded {
    print(type(of: value), type(of: value).name, value.summary())
}

// Nested do/catch: an inner `do` with a non-exhaustive catch rethrows to the outer one,
// catch patterns with `where`, and an error converted to another error type.
// Ownership: a key used after the call is passed as `copy key` (valid Swift 5.9+).
enum ParseError: Error {
    case empty
    case notNumber(String)
    case outOfRange(Int)
}

enum ConfigError: Error {
    case missing(key: String)
    case invalid(key: String, reason: String)
}

func parse(_ s: String) throws -> Int {
    if s.isEmpty {
        throw ParseError.empty
    }
    guard let n = Int(s) else {
        throw ParseError.notNumber(s)
    }
    guard (0...100).contains(n) else {
        throw ParseError.outOfRange(n)
    }
    return n
}

func load(_ key: String, _ raw: String?) throws -> Int {
    guard let raw = raw else {
        throw ConfigError.missing(key: key)
    }
    do {
        return try parse(raw)
    } catch ParseError.outOfRange(let n) where n > 100 {
        print("  clamping \(key)")
        return 100
    } catch {
        throw ConfigError.invalid(key: key, reason: "\(error)")
    }
}

let inputs: [(String, String?)] = [("a", "42"), ("b", nil), ("c", "abc"), ("d", "250"), ("e", "-5"), ("f", "")]
for (key, raw) in inputs {
    do {
        do {
            let v = try load(copy key, raw)
            print("\(key) = \(v)")
        } catch ConfigError.missing(let k) {
            print("\(k) missing, using default")
        }
    } catch ConfigError.invalid(let k, let reason) {
        print("\(k) invalid: \(reason)")
    } catch {
        print("other: \(error)")
    }
}

func classify(_ s: String) -> String {
    do {
        let n = try parse(s)
        return "ok \(n)"
    } catch ParseError.notNumber(let text) where text.count > 3 {
        return "long junk"
    } catch ParseError.notNumber {
        return "junk"
    } catch let e as ParseError {
        return "parse error \(e)"
    } catch {
        return "unknown"
    }
}

print(classify("7"), classify("xy"), classify("hello"), classify("101"), classify(""))

enum ParseError: Error {
    case empty
    case invalid(String)
}

func parseDigit(_ s: String) throws(ParseError) -> Int {
    if s.isEmpty {
        throw .empty
    }
    if s == "7" {
        return 7
    }
    throw ParseError.invalid(s)
}

func sumDigits(_ a: String, _ b: String) throws(ParseError) -> Int {
    let x = try parseDigit(a)
    let y = try parseDigit(b)
    return x + y
}

do {
    print(try sumDigits("7", "7"))
    print(try sumDigits("7", "x"))
} catch .invalid(let s) {
    print("invalid input: \(s)")
} catch .empty {
    print("empty input")
}

do {
    _ = try parseDigit("")
} catch {
    print("caught: \(error)")
}
print(try? parseDigit("7"))

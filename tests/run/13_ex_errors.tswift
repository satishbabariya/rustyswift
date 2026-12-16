// Errors: throws, typed throws, do/catch, guard, optionals.

enum ParseError: Error {
    case empty
    case invalidDigit(Character, at: Int)
    case overflow
}

func parseDigit(_ c: Character, at index: Int) throws(ParseError) -> Int {
    switch c {
    case "0"..."9":
        return c.wholeNumberValue!
    default:
        throw ParseError.invalidDigit(c, at: index)
    }
}

func parseNumber(_ text: borrowing String) throws(ParseError) -> Int {
    guard !text.isEmpty else {
        throw .empty
    }
    var value = 0
    for (i, c) in text.chars().enumerated() {
        let digit = try parseDigit(c, at: i)
        guard value < 100_000_000 else { throw ParseError.overflow }
        value = value * 10 + digit
    }
    return value
}

func firstEven(_ xs: borrowing [Int]) -> Int? {
    for x in xs.iter() where x % 2 == 0 {
        return x
    }
    return nil
}

func report(_ input: String) {
    do {
        let n = try parseNumber(input)
        print("parsed \(n)")
    } catch .invalidDigit(let c, at: let i) {
        print("bad digit '\(c)' at \(i)")
    } catch ParseError.empty {
        print("empty input")
    } catch {
        print("other error: \(error)")
    }
}

report("12345")
report("12a45")
report("")

let maybe = firstEven([1, 3, 4, 7])
if let x = maybe, x > 2 {
    print("first even above two: \(x)")
} else {
    print("none")
}
let fallback = firstEven([1, 3]) ?? -1
let forced = try! parseNumber("42")
let optional = try? parseNumber("x")
print(fallback, forced, optional == nil ? "failed" : "ok")

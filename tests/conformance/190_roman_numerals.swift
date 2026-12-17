// Roman numerals: integer to numeral with a table of (value, symbol) pairs, numeral to integer
// with subtractive pairs, round-trip validation, and rejecting unknown characters.
// Ownership: fromRoman borrows its argument (valid Swift 5.9+).
func toRoman(_ number: Int) -> String {
    let table: [(Int, String)] = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
        (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ]
    var n = number
    var out = ""
    for (v, s) in table {
        while n >= v {
            out += s
            n -= v
        }
    }
    return out
}

func value(of c: Character) -> Int? {
    switch c {
    case "I": return 1
    case "V": return 5
    case "X": return 10
    case "L": return 50
    case "C": return 100
    case "D": return 500
    case "M": return 1000
    default: return nil
    }
}

func fromRoman(_ s: borrowing String) -> Int? {
    var total = 0
    let vals = s.map { value(of: $0) }
    for i in 0..<vals.count {
        guard let v = vals[i] else {
            return nil
        }
        if i + 1 < vals.count, let next = vals[i + 1], next > v {
            total -= v
        } else {
            total += v
        }
    }
    return total
}

func isCanonical(_ s: String) -> Bool {
    guard let n = fromRoman(s), n > 0 else {
        return false
    }
    return toRoman(n) == s
}

print([1994, 2024, 4, 3999, 14].map(toRoman))
print(["MCMXCIV", "XLII", "IIII", "ABC"].map { fromRoman($0) ?? -1 })
print(["XLII", "IIII", "VX", ""].map(isCanonical))
var sum = 0
for r in ["X", "XX", "XXX"] {
    sum += fromRoman(r)!
}
print(sum, toRoman(sum))

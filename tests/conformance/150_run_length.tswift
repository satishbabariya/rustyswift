// Run-length encoding over Characters: encode to (Character, count) runs, render compactly,
// parse the compact form back (multi-digit counts), and check round trips, including
// emoji and combining sequences that are single Characters.
// Ownership: helpers take `borrowing` strings and iterate over a `copy` (valid Swift 5.9+).
struct Run: Equatable {
    let ch: Character
    var count: Int
}

func encode(_ s: borrowing String) -> [Run] {
    var runs: [Run] = []
    for ch in copy s {
        if let last = runs.last, last.ch == ch {
            runs[runs.count - 1].count += 1
        } else {
            runs.append(Run(ch: ch, count: 1))
        }
    }
    return runs
}

func render(_ runs: borrowing [Run]) -> String {
    runs.map { $0.count == 1 ? String($0.ch) : "\($0.count)\($0.ch)" }.joined()
}

enum DecodeError: Error {
    case danglingCount(Int)
}

func decode(_ s: borrowing String) throws -> String {
    var out = ""
    var pending = 0
    for ch in copy s {
        if let digit = ch.wholeNumberValue, ch.isASCII {
            pending = pending * 10 + digit
        } else {
            out += String(repeating: String(ch), count: max(pending, 1))
            pending = 0
        }
    }
    if pending > 0 { throw DecodeError.danglingCount(pending) }
    return out
}

let samples = ["aaabccddddd", "abc", "", "zzzzzzzzzzzzq", "🙂🙂🙂x", "e\u{301}e\u{301}é"]
for s in samples {
    let runs = encode(s)
    let packed = render(runs)
    let back = (try? decode(packed)) ?? "<error>"
    print("\"\(s)\" -> \"\(packed)\" runs=\(runs.count) ok=\(back == s)")
}
print(encode("aab") == [Run(ch: "a", count: 2), Run(ch: "b", count: 1)])
do {
    print(try decode("3x12y"))
    print(try decode("ab4"))
} catch DecodeError.danglingCount(let n) {
    print("dangling count \(n)")
}
let longest = encode("abbcccbbbbba").max { $0.count < $1.count }!
print(longest.ch, longest.count)

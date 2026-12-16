// Run-length encoding of Strings: runs of Characters (grapheme clusters, not scalars) encoded as
// count+character, decoded by accumulating digits with wholeNumberValue, and round-tripped.
// Ownership: encode and decode borrow their arguments (valid Swift 5.9+).
func encode(_ s: borrowing String) -> String {
    var out = ""
    var prev: Character? = nil
    var run = 0
    for c in copy s {
        if c == prev {
            run += 1
        } else {
            if let p = prev {
                out += "\(run)\(p)"
            }
            prev = c
            run = 1
        }
    }
    if let p = prev {
        out += "\(run)\(p)"
    }
    return out
}

func decode(_ s: borrowing String) -> String {
    var out = ""
    var n = 0
    for c in copy s {
        if let d = c.wholeNumberValue {
            n = n * 10 + d
        } else {
            out += String(repeating: c, count: n)
            n = 0
        }
    }
    return out
}

for s in ["aaabccdddd", "abc", "", "zzzzzzzzzzzz", "a\u{301}a\u{301}b"] {
    let e = encode(s)
    print("[\(e)]", decode(e) == s, e.count, s.count)
}

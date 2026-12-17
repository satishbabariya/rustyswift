import Foundation

// split(separator:) drops empty pieces, unless omittingEmptySubsequences is false; it matches
// whole characters (a separator followed by a combining mark is not a match).
let texts = [",a,,b,", "a", "", ",,,", "x, y, z", "e\u{301},e,\u{301}e", "naïve,café"]
for t in texts {
    let pieces = t.split(separator: ",")
    print(pieces.count, pieces.joined(separator: "|"), t.split(separator: ",", omittingEmptySubsequences: false).joined(separator: "|"))
}
print("a--b----c--".split(borrow "--").map { String($0) }, "a--b----c--".split(separator: "-"))
print("one two  three".split(separator: " ").map { $0.uppercased() })
print("a,b,c".contains(","), "a\u{301}b".contains("a"), "abcabc".ranges(of: "bc").count)

import Foundation

// split(separator:) drops empty pieces, components(separatedBy:) keeps them; both match whole
// characters (a separator followed by a combining mark is not a match).
let texts = [",a,,b,", "a", "", ",,,", "x, y, z", "e\u{301},e,\u{301}e", "naïve,café"]
for t in texts {
    let pieces = t.split(separator: ",")
    print(pieces.count, pieces.joined(separator: "|"), t.components(separatedBy: ",").joined(separator: "|"))
}
print("a--b----c--".components(separatedBy: "--"), "a--b----c--".split(separator: "-"))
print("one two  three".split(separator: " ").map { $0.uppercased() })
print("a,b,c".contains(","), "a\u{301}b".contains("a"), "abcabc".ranges(of: "bc").count)

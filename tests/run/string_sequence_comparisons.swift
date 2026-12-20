// A String's Sequence comparisons with another String, a Substring or an Array of Characters:
// `elementsEqual(_:)`, `starts(with:)`, `lexicographicallyPrecedes(_:)` and their `by:` forms,
// on either side, Character by Character (grapheme clusters, canonical equivalence).
let s = "hello"
let cs: [Character] = ["h", "e"]
print("ab".elementsEqual("ab"), "ab".elementsEqual("abc"), "abc".elementsEqual("ab"), "".elementsEqual(""))
print(s.starts(with: cs), s.starts(with: ["h", "x"]), s.starts(with: "he"), s.starts(with: s.dropFirst()))
print(cs.lexicographicallyPrecedes("hz"), cs.elementsEqual("he"), cs.starts(with: "h"))
print("ab".elementsEqual(["a", "b"]), "ab".lexicographicallyPrecedes(["a", "c"]))
print(s.lexicographicallyPrecedes(cs), "b".lexicographicallyPrecedes("ab"), "ab".lexicographicallyPrecedes("abc"))
let words = ["pear", "apple", "pear"]
print(words[0].elementsEqual(words[1]), words[0].elementsEqual(words[2]), words.map { $0.lexicographicallyPrecedes("b") })
let t = "e\u{301}"
print(t.elementsEqual("\u{e9}"), t.starts(with: "e"), t.lexicographicallyPrecedes("\u{e9}"))
print(s.starts(with: "HE", by: { $0.uppercased() == $1.uppercased() }))
print(s.elementsEqual("HELLO", by: { $0.uppercased() == $1.uppercased() }))
print(s.lexicographicallyPrecedes("HELLO", by: { $0.uppercased() < $1.uppercased() }))
print(s.elementsEqual(s.reversed()), "abba".elementsEqual("abba".reversed()))
let sub = s.dropFirst(2)
print(sub.elementsEqual("llo"), s.elementsEqual(sub), sub.lexicographicallyPrecedes(s))
func same(_ a: String, _ b: borrowing String) -> Bool { a.elementsEqual(copy b) }
print(same(s, "hello"), s)

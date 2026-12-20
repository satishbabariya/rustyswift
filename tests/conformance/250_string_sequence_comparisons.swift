// A String is a Sequence of Characters: `elementsEqual`, `starts(with:)` and
// `lexicographicallyPrecedes` compare it with another String, a Substring or an Array of
// Characters, Character by Character, on either side.

let name = "swift"
let letters: [Character] = ["s", "w", "i", "f", "t"]

print(name.elementsEqual("swift"), name.elementsEqual("swifty"), name.elementsEqual(letters))
print(letters.elementsEqual(name), letters.starts(with: "sw"), letters.lexicographicallyPrecedes("swim"))
print(name.starts(with: letters.prefix(3)), name.starts(with: ["s", "x"]), name.starts(with: "sw"))
print(name.lexicographicallyPrecedes("swim"), "swim".lexicographicallyPrecedes(name), name.lexicographicallyPrecedes(name))

// a Substring on either side
let tail = name.dropFirst(2)
print(tail.elementsEqual("ift"), name.elementsEqual(tail), tail.lexicographicallyPrecedes(name))

// Characters are grapheme clusters, compared by canonical equivalence
let cafe1 = "caf\u{e9}"
let cafe2 = "cafe\u{301}"
print(cafe1.elementsEqual(cafe2), cafe2.starts(with: "cafe"), cafe1.count, cafe2.count)

// the `by:` forms
let shout = "SWIFT"
print(name.elementsEqual(shout, by: { $0.uppercased() == $1.uppercased() }))
print(name.starts(with: "SW", by: { $0.uppercased() == $1.uppercased() }))
print(shout.lexicographicallyPrecedes(name, by: { $0.lowercased() < $1.lowercased() }))

// sorting words with the comparison
let words = ["pear", "apple", "fig", "applesauce"]
print(words.sorted { $0.lexicographicallyPrecedes($1) })
print(words.filter { $0.starts(with: ["a", "p"]) })

// palindromes
for w in ["level", "swift", "", "noon"] {
    print(w, w.elementsEqual(w.reversed()))
}

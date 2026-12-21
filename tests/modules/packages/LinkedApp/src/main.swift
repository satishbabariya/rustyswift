import Linked

final class Word: Linked {
    let label: String
    init(_ l: String) { label = l }
    var next: Word? { nil }
    func joined(_ other: Word) -> Word { Word(label + "-" + other.label) }
}

class Loud: Chain {
    override func joined(_ other: Chain) -> Self { print("loud"); return Self(label.uppercased() + other.label, other) }
}

let w = Word("a"), c = Chain("c"), l = Loud("l")
print(walk(w, Word("b")), walk(c, c), walk(l, l))
print(l.joined(c).label, w.joined(w).label)
let xs: [any Linked] = [w, c, l]
for x in xs { print(x.label, x.next?.label ?? "-") }

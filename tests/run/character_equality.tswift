// Character and String equality: byte-equal, Latin-1 (the inlined fast path) and canonical
// equivalence (the tables).
let cs: [Character] = ["a", "é", "e\u{301}", "+", "Å", "A\u{30A}", "\u{212B}", "ß"]
for a in borrow cs {
    var row = ""
    for b in borrow cs {
        row += a == b ? "=" : "."
    }
    print(row)
}
var n = 0
for c in "1+2-(é*e\u{301})" {
    switch c {
    case "+", "-": n += 1
    case "é": n += 10
    default: if let d = c.wholeNumberValue { n += 100 * d }
    }
}
print(n, "٣".first!.wholeNumberValue ?? -1)
print("caf\u{E9}" == "cafe\u{301}", "café" == "cafe", "Straße" != "Strasse")

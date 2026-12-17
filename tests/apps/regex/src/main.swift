func show(_ pattern: String, _ inputs: [String]) {
    do {
        let re = try Regex(pattern)
        var row: [String] = []
        for s in inputs { row.append((re.isMatch(s) ? "+" : "-") + s) }
        print(pattern.padded(14) + " " + row.joined(separator: " "))
    } catch {
        print(pattern.padded(14) + " error \(error)")
    }
}

extension String {
    func padded(_ n: Int) -> String {
        count >= n ? copy self : self + String(repeating: " ", count: n - count)
    }
}

print("== membership ==")
show("abc", ["abc", "xabcx", "ab", ""])
show("^abc$", ["abc", "xabc", "abcx"])
show("a*b", ["b", "aaab", "aaa", "cab"])
show("^a+b?$", ["a", "aab", "b", "abb"])
show("colou?r", ["color", "colour", "colouur"])
show("^(cat|dog)s?$", ["cat", "dogs", "cats", "cow"])
show("^[a-c]+$", ["abcabc", "abd", ""])
show("^[^0-9]*$", ["hello", "h3llo", ""])
show("^\\d+(\\.\\d+)?$", ["42", "3.14", "3.", ".5"])
show("^\\w+@\\w+\\.com$", ["joe@mail.com", "joe@mail.org", "@x.com"])
show("^(a|b)*abb$", ["abb", "aababb", "abab", "babb"])
show("^((a*)*)*$", ["", "aaaa", "aab"])
show("x|", ["x", "y", ""])

print("== errors ==")
show("(ab", [])
show("ab)", [])
show("*a", [])
show("[abc", [])
show("a\\", [])
show("[z-a]", [])

print("== find all ==")
let log = "2024-01-05 ok; 2024-02-17 fail; 1999-12-31 ok; 20x4-01-01 bad"
do {
    let dates = try Regex("\\d\\d\\d\\d-\\d\\d-\\d\\d")
    print("dates:", dates.matches(in: log))
    let words = try Regex("[a-z]+")
    print("words:", words.matches(in: log))
    let years = try Regex("(19|20)\\d\\d")
    print("years:", years.matches(in: log).count)
    let empty = try Regex("a*")
    print("a* over baab:", empty.matches(in: "baab"))
} catch {
    print("unexpected:", error)
}

print("== groups ==")
do {
    let kv = try Regex("(\\w+)=(\\w*)")
    let line = Array("name=rustyswift version=1 empty= flag")
    var from = 0
    while let m = kv.firstMatch(in: line, from: from) {
        print("  key=\(m.group(1, in: line) ?? "?") value=\"\(m.group(2, in: line) ?? "?")\" at \(m.range.lowerBound)..<\(m.range.upperBound)")
        from = m.range.upperBound
    }
    let opt = try Regex("a(b)?c")
    let s = Array("ac abc")
    if let m = opt.firstMatch(in: s) {
        print("  a(b)?c on 'ac': group 1 = \(m.group(1, in: s) ?? "nil")")
    }
    let greedy = try Regex("<(.*)>")
    let html = Array("<a><b>")
    print("  greedy <(.*)> captures:", greedy.firstMatch(in: html)!.group(1, in: html)!)
    let lazyish = try Regex("<([^>]*)>")
    print("  <([^>]*)> finds:", lazyish.matches(in: "<a><b>"))
} catch {
    print("unexpected:", error)
}

print("== replace ==")
do {
    let swap = try Regex("(\\w+) (\\w+)")
    print(swap.replace(in: "hello world, good night", with: "$2 $1"))
    let dates = try Regex("(\\d+)-(\\d+)-(\\d+)")
    print(dates.replace(in: "due 2024-03-09 and 2025-12-01", with: "$3/$2/$1"))
    let spaces = try Regex("\\s+")
    print("[" + spaces.replace(in: "  too   many    spaces ", with: " ") + "]")
} catch {
    print("unexpected:", error)
}

print("== grep ==")
let poem = """
Tyger Tyger, burning bright,
In the forests of the night;
What immortal hand or eye,
Could frame thy fearful symmetry?
In what distant deeps or skies.
Burnt the fire of thine eyes?
"""
let lines = poem.split(separator: "\n").map { String($0) }
for p in ["(?i)", "^In ", "[Tt]h(e|y|ine) ", "\\?$", "fire|eye", "^[A-Z]\\w+ \\w+,"] {
    do {
        let re = try Regex(p)
        var hits: [Int] = []
        for (i, l) in lines.enumerated() where re.isMatch(l) { hits.append(i + 1) }
        print("grep \(p): lines \(hits) (\(re.instructionCount) instructions)")
    } catch {
        print("grep \(p): \(error)")
    }
}

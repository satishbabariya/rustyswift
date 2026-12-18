// `for x in borrow s` over a sequence parameter, or over a Set or an Array of a generic element
// (docs/design/proposals/stdlib-in-rustyswift.md §5.2): each `x` is a borrow of the element, copied
// only where the loop keeps it. Its output equals swiftc's for the same program without `borrow`.

struct Tag: Hashable, Comparable {
    var name: String
    static func < (a: Tag, b: Tag) -> Bool { a.name < b.name }
}

func keepLong<S: Sequence>(_ words: S, _ seen: Set<String>) -> [String] where S.Element == String {
    var out: [String] = []
    for w in borrow words where w.count > 2 {
        if seen.contains(w) { continue }
        out.append(w)
    }
    return out
}

func firstPair<S: Sequence>(_ pairs: S, over limit: Int) -> String where S.Element == (String, Int) {
    outer: for (name, n) in borrow pairs {
        for k in 0..<n {
            if k > limit { break outer }
        }
        if n == 0 { continue outer }
        return "\(name) \(n)"
    }
    return "-"
}

func names<S: Sequence>(_ tags: S) -> String where S.Element == Tag {
    var s = ""
    for t in borrow tags {
        s += t.name + (t < Tag(name: "m") ? "<" : ">")
    }
    return s
}

extension Set {
    func countIn(_ other: Set<Element>) -> Int {
        var n = 0
        for e in borrow self {
            if other.contains(e) { n += 1 }
        }
        return n
    }
    func keptCopies() -> [Element] {
        var out: [Element] = []
        for e in borrow self {
            out.append(e)
        }
        return out
    }
}

extension Array where Element: Comparable {
    func largest() -> Element? {
        var best: Element? = nil
        for e in borrow self {
            if best == nil || e > best! { best = e }
        }
        return best
    }
}

func collect<T: Hashable>(_ xs: [T], into s: inout Set<T>) -> Int {
    var added = 0
    for x in borrow xs {
        if !s.contains(x) {
            s.insert(x)
            added += 1
        }
    }
    return added
}

// a parameter used again after the loop: the loop takes a copy of it
func twice<S: Sequence>(_ s: S) -> Int where S.Element == String {
    var n = 0
    for w in borrow s { n += w.count }
    for w in borrow s { n += w.count }
    return n + Array(s).count
}

let words = ["ox", "pear", "fig", "banana", "pear"]
let seen: Set = ["fig"]
print(keepLong(borrow words, seen), keepLong(words, seen), keepLong(Set(["kiwi"]), seen), words.count)
print(firstPair([("a", 0), ("b", 2), ("c", 1)], over: 5), firstPair([("a", 9)], over: 3))
let tags = [Tag(name: "x"), Tag(name: "b")]
print(names(borrow tags), names(Set([Tag(name: "q")])), tags.count)
let s: Set = ["a", "b", "c"]
print(s.countIn(["b", "c", "d"]), s.keptCopies().sorted(), Set([1, 2]).countIn([2]))
print([3, 9, 4].largest() ?? 0, ["b", "a"].largest() ?? "", [Int]().largest() ?? -1)
var into: Set<String> = ["a"]
print(collect(["a", "b", "b", "c"], into: &into), into.sorted())
var nums: Set<Int> = []
nums.insert(4)
nums.insert(4)
print(nums.count, nums.insert(5).inserted, nums.insert(5).inserted)
print(twice(borrow words), twice(["ab", "c"]))

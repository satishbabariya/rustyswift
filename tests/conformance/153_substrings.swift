// Substrings: split into Substrings and convert back with String(_:), prefix/suffix/dropFirst/
// dropLast, split keeping empty pieces, slicing around firstIndex(of:), and capitalizing words.
let csv = "name,age,,city"
let parts = csv.split(separator: ",")
print(parts.count, parts.map { String($0) })
let all = csv.split(separator: ",", omittingEmptySubsequences: false)
print(all.count, all.map { String($0) })
let path = "/usr/local/bin/swift"
let comps = path.split(separator: "/").map { String($0) }
print(comps, comps.joined(separator: "|"))
let word = "Substring"
print(String(word.prefix(3)), String(word.suffix(4)), String(word.dropFirst(3)), String(word.dropLast(6)))
let sentence = "the quick brown fox"
if let sp = sentence.firstIndex(of: " ") {
    let first = sentence[..<sp]
    let rest = sentence[sentence.index(after: sp)...]
    print("[\(first)]", "[\(rest)]")
}
let words = sentence.split(separator: " ")
let caps = words.map { $0.prefix(1).uppercased() + $0.dropFirst() }
print(caps.joined(separator: " "))
let lens = words.map { $0.count }
print(lens, lens.reduce(0, +))
let longest = words.max { $0.count < $1.count }!
print(longest, longest.count, String(longest) == "quick")

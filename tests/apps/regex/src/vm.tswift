/// A match: the overall range and each group's range, as character offsets.
struct Match {
    let range: Range<Int>
    let groups: [Range<Int>?]

    func text(in chars: borrowing [Character]) -> String {
        String(chars[range])
    }

    func group(_ i: Int, in chars: borrowing [Character]) -> String? {
        guard let r = groups[i - 1] else { return nil }
        return String(chars[r])
    }
}

private struct Thread {
    let pc: Int
    let saves: [Int]
}

/// A compiled pattern. Matching is Pike's VM: threads advance in lock step, one character at a
/// time, so the cost is linear in the input; leftmost threads win, which gives the usual
/// greedy/leftmost-first behaviour.
struct Regex {
    let pattern: String
    private let program: Program

    init(_ pattern: borrowing String) throws(RegexError) {
        var parser = RegexParser(pattern)
        let root = try parser.parse()
        self.pattern = copy pattern
        program = compile(root, groups: parser.groups)
    }

    var instructionCount: Int { program.count }

    private func addThread(_ list: inout [Thread], _ seen: inout Set<Int>, _ pc: Int, _ saves: [Int], _ at: Int, _ len: Int) {
        if seen.contains(pc) { return }
        seen.insert(pc)
        switch program.edges[pc] {
        case .jump(let to):
            addThread(&list, &seen, to, saves, at, len)
        case .split(let a, let b):
            addThread(&list, &seen, a, copy saves, at, len)
            addThread(&list, &seen, b, saves, at, len)
        case .save(let slot):
            var s = saves
            s[slot] = at
            addThread(&list, &seen, pc + 1, s, at, len)
        case .assertStart:
            if at == 0 { addThread(&list, &seen, pc + 1, saves, at, len) }
        case .assertEnd:
            if at == len { addThread(&list, &seen, pc + 1, saves, at, len) }
        default:
            list.append(Thread(pc: pc, saves: saves))
        }
    }

    /// The leftmost match starting at or after `from`.
    func firstMatch(in chars: borrowing [Character], from: Int = 0) -> Match? {
        let slots = 2 * (program.groups + 1)
        var start = from
        while start <= chars.count {
            if let m = matchAt(chars, start, slots) { return m }
            start += 1
        }
        return nil
    }

    private func matchAt(_ chars: borrowing [Character], _ start: Int, _ slots: Int) -> Match? {
        var current: [Thread] = []
        var seen: Set<Int> = []
        addThread(&current, &seen, 0, Array(repeating: -1, count: slots), start, chars.count)
        var best: [Int]? = nil
        var at = start
        while !current.isEmpty {
            var next: [Thread] = []
            var nextSeen: Set<Int> = []
            for t in current {
                switch program.edges[t.pc] {
                case .match:
                    best = t.saves
                    // lower-priority threads are cut off
                    break
                case .char(let c):
                    if at < chars.count && chars[at] == c { addThread(&next, &nextSeen, t.pc + 1, t.saves, at + 1, chars.count) }
                    continue
                case .any:
                    if at < chars.count && chars[at] != "\n" { addThread(&next, &nextSeen, t.pc + 1, t.saves, at + 1, chars.count) }
                    continue
                case .set(let s):
                    if at < chars.count && s.contains(chars[at]) { addThread(&next, &nextSeen, t.pc + 1, t.saves, at + 1, chars.count) }
                    continue
                default:
                    continue
                }
                break
            }
            if at >= chars.count { break }
            current = next
            at += 1
        }
        guard let s = best else { return nil }
        var groups: [Range<Int>?] = []
        var g = 1
        while g <= program.groups {
            let a = s[2 * g]
            let b = s[2 * g + 1]
            groups.append(a >= 0 && b >= a ? a..<b : nil)
            g += 1
        }
        return Match(range: s[0]..<s[1], groups: groups)
    }

    /// All non-overlapping matches, left to right.
    func matches(in text: borrowing String) -> [String] {
        let chars = Array(text)
        var out: [String] = []
        var from = 0
        while let m = firstMatch(in: chars, from: from) {
            out.append(m.text(in: chars))
            from = m.range.isEmpty ? m.range.upperBound + 1 : m.range.upperBound
            if from > chars.count { break }
        }
        return out
    }

    func isMatch(_ text: borrowing String) -> Bool {
        firstMatch(in: Array(text)) != nil
    }

    /// Replaces every match; `$1`…`$9` in the template refer to groups.
    func replace(in text: borrowing String, with template: borrowing String) -> String {
        let chars = Array(text)
        let tmpl = Array(template)
        var out = ""
        var from = 0
        var copied = 0
        while let m = firstMatch(in: chars, from: from) {
            out += String(chars[copied..<m.range.lowerBound])
            var i = 0
            while i < tmpl.count {
                if tmpl[i] == "$", i + 1 < tmpl.count, let d = tmpl[i + 1].wholeNumberValue, d >= 1, d <= m.groups.count {
                    out += m.group(d, in: chars) ?? ""
                    i += 2
                } else {
                    out.append(tmpl[i])
                    i += 1
                }
            }
            copied = m.range.upperBound
            from = m.range.isEmpty ? m.range.upperBound + 1 : m.range.upperBound
            if from > chars.count { break }
        }
        if copied < chars.count { out += String(chars[copied...]) }
        return out
    }
}

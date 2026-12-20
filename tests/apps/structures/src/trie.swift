final class TrieNode {
    var children: [Character: TrieNode] = [:]
    var isWord = false
    var count = 0   // how many inserted words pass through this node
}

struct Trie {
    private let root = TrieNode()
    private(set) var wordCount = 0

    mutating func insert(_ word: String) {
        var node = root
        for ch in word.lowercased() {
            if let next = node.children[ch] {
                node = next
            } else {
                let next = TrieNode()
                node.children[ch] = next
                node = next
            }
            node.count += 1
        }
        if !node.isWord {
            node.isWord = true
            wordCount += 1
        }
    }

    private func find(_ prefix: String) -> TrieNode? {
        var node = root
        for ch in prefix.lowercased() {
            guard let next = node.children[ch] else { return nil }
            node = next
        }
        return node
    }

    func contains(_ word: String) -> Bool {
        find(word)?.isWord ?? false
    }

    func countWords(withPrefix prefix: String) -> Int {
        guard let node = find(prefix) else { return 0 }
        return prefix.isEmpty ? wordCount : node.count
    }

    /// The words under `prefix`, in alphabetical order, at most `limit` of them.
    func complete(_ prefix: String, limit: Int = .max) -> [String] {
        guard let start = find(prefix) else { return [] }
        var out: [String] = []
        func walk(_ node: TrieNode, _ sofar: String) {
            if out.count >= limit { return }
            if node.isWord { out.append(sofar) }
            for ch in node.children.keys.sorted() {
                walk(node.children[ch]!, sofar + String(ch))
            }
        }
        walk(start, prefix.lowercased())
        return out
    }

    /// The longest prefix every inserted word shares.
    var commonPrefix: String {
        var node = root
        var out = ""
        while node.children.count == 1 && !node.isWord, let (ch, next) = node.children.first {
            out.append(ch)
            node = next
        }
        return out
    }
}

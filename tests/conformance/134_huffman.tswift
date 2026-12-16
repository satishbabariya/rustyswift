// Huffman coding: count characters, build the tree with a deterministic priority queue
// (weight, then creation order), derive the code table, encode to a bit string, decode it
// back, and report the compression ratio.
// Ownership: helpers take `borrowing` parameters and the decoder restarts from a `copy` of
// the root (valid Swift 5.9+).
indirect enum HuffTree {
    case leaf(Character, Int)
    case node(HuffTree, HuffTree, Int)

    var weight: Int {
        switch self {
        case .leaf(_, let w): return w
        case .node(_, _, let w): return w
        }
    }
}

struct Entry {
    let tree: HuffTree
    let order: Int
}

struct MinQueue {
    private var items: [Entry] = []
    var count: Int { items.count }

    mutating func push(_ e: Entry) {
        let key = (e.tree.weight, e.order)
        let idx = items.firstIndex { (other: Entry) in key < (other.tree.weight, other.order) } ?? items.count
        items.insert(e, at: idx)
    }

    mutating func pop() -> Entry? {
        items.isEmpty ? nil : items.removeFirst()
    }
}

func frequencies(_ text: borrowing String) -> [(Character, Int)] {
    var counts: [Character: Int] = [:]
    for ch in copy text {
        counts[ch, default: 0] += 1
    }
    return counts.sorted { a, b in a.value != b.value ? a.value > b.value : a.key < b.key }
        .map { ($0.key, $0.value) }
}

func buildTree(_ freqs: borrowing [(Character, Int)]) -> HuffTree? {
    var queue = MinQueue()
    var order = 0
    for (ch, n) in freqs.sorted(by: { $0.0 < $1.0 }) {
        queue.push(Entry(tree: .leaf(ch, n), order: order))
        order += 1
    }
    while queue.count > 1 {
        let a = queue.pop()!
        let b = queue.pop()!
        let total = a.tree.weight + b.tree.weight
        let merged = HuffTree.node(a.tree, b.tree, total)
        queue.push(Entry(tree: merged, order: order))
        order += 1
    }
    return queue.pop()?.tree
}

func codes(_ tree: HuffTree, _ prefix: String = "", into table: inout [Character: String]) {
    switch tree {
    case .leaf(let ch, _):
        table[ch] = prefix.isEmpty ? "0" : prefix
    case .node(let l, let r, _):
        codes(l, prefix + "0", into: &table)
        codes(r, prefix + "1", into: &table)
    }
}

func encode(_ text: borrowing String, _ table: borrowing [Character: String]) -> String {
    text.map { table[$0]! }.joined()
}

func decode(_ bits: borrowing String, _ tree: borrowing HuffTree) -> String {
    var out = ""
    var node = copy tree
    for bit in copy bits {
        if case .node(let l, let r, _) = node {
            node = bit == "0" ? l : r
        }
        if case .leaf(let ch, _) = node {
            out.append(ch)
            node = copy tree
        }
    }
    return out
}

func depth(_ t: HuffTree) -> Int {
    switch t {
    case .leaf: return 0
    case .node(let l, let r, _): return 1 + max(depth(l), depth(r))
    }
}

for text in ["abracadabra", "mississippi river", "aaaa"] {
    let freqs = frequencies(text)
    print("\"\(text)\" freqs:", freqs.map { "\($0.0)=\($0.1)" }.joined(separator: " "))
    guard let tree = buildTree(freqs) else { continue }
    var table: [Character: String] = [:]
    codes(copy tree, into: &table)
    let rows = table.sorted { a, b in a.value.count != b.value.count ? a.value.count < b.value.count : a.key < b.key }
    print("  codes:", rows.map { "\($0.key):\($0.value)" }.joined(separator: " "))
    let bits = encode(text, table)
    print("  bits:", bits.count, "vs", text.count * 8, "depth", depth(copy tree), "weight", tree.weight)
    let back = decode(bits, tree)
    print("  roundtrip:", back == text, back.count == text.count)
    if bits.count <= 40 {
        print("  " + bits)
    }
}

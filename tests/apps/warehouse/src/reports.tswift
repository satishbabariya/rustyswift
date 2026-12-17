extension Collection where Element == Stock {
    var totalUnits: Int { reduce(0) { $0 + $1.quantity } }
    var totalValue: Int { reduce(0) { $0 + $1.value } }
}

extension Sequence where Element == Stock? {
    /// The stocked bins only.
    var stocked: [Stock] { compactMap { $0 } }
}

/// The `n` largest elements by a key, largest first; ties keep their order.
func top<C: Collection>(_ n: Int, of c: borrowing C, by key: (C.Element) -> Int) -> [C.Element] {
    var ranked: [(Int, Int, C.Element)] = []
    var i = 0
    for e in c {
        ranked.append((key(copy e), i, e))
        i += 1
    }
    ranked.sort { $0.0 != $1.0 ? $0.0 > $1.0 : $0.1 < $1.1 }
    return ranked.prefix(n).map { $0.2 }
}

/// Splits a collection into runs of equal keys.
func runs<C: Collection, K: Equatable>(_ c: borrowing C, by key: (C.Element) -> K) -> [(K, Int)] {
    var out: [(K, Int)] = []
    for e in c {
        let k = key(copy e)
        if let last = out.last, last.0 == k {
            out[out.count - 1].1 += 1
        } else {
            out.append((k, 1))
        }
    }
    return out
}

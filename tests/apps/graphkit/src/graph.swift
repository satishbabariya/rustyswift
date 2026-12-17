/// A directed graph over hashable node keys. Edges point from a node to the nodes it depends on.
public struct Graph<Node: Hashable & Comparable> {
    private var edges: [Node: [Node]] = [:]
    private var order: [Node] = []

    public init() {}

    public var nodes: [Node] { copy order }

    public var count: Int { order.count }

    public mutating func add(_ n: Node) {
        if edges[n] == nil {
            edges[n] = []
            order.append(n)
        }
    }

    /// Records that `from` depends on `to`; adds either node if missing.
    public mutating func connect(_ from: Node, _ to: Node) {
        add(copy from)
        add(copy to)
        if !edges[from]!.contains(to) {
            edges[from]!.append(to)
        }
    }

    public func successors(_ n: borrowing Node) -> [Node] {
        edges[n] ?? []
    }

    public func predecessors(_ n: borrowing Node) -> [Node] {
        var out: [Node] = []
        for m in borrow order {
            if edges[m]!.contains(n) { out.append(copy m) }
        }
        return out
    }

    public var edgeCount: Int {
        var total = 0
        for (_, targets) in borrow edges { total += targets.count }
        return total
    }
}

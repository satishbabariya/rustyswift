public enum GraphError<Node>: Error {
    case cycle([Node])
    case missing(Node)
}

extension Graph {
    /// Kahn's algorithm. Dependencies come before dependents; ties break by node order.
    public func topologicalOrder() throws(GraphError<Node>) -> [Node] {
        var remaining: [Node: Int] = [:]
        for n in nodes { remaining[copy n] = successors(n).count }
        var ready = nodes.filter { remaining[$0]! == 0 }.sorted()
        var out: [Node] = []
        while !ready.isEmpty {
            let n = ready.removeFirst()
            for p in predecessors(n) {
                remaining[p]! -= 1
                if remaining[p]! == 0 {
                    ready.append(copy p)
                    ready.sort()
                }
            }
            out.append(n)
        }
        if out.count < count {
            throw GraphError.cycle(findCycle() ?? [])
        }
        return out
    }

    /// Returns one cycle as a path that starts and ends on the same node, if any.
    public func findCycle() -> [Node]? {
        // 0 = unvisited, 1 = on stack, 2 = done
        var state: [Node: Int] = [:]
        var stack: [Node] = []
        for start in nodes.sorted() {
            if state[start, default: 0] != 0 { continue }
            if let c = visit(copy start, &state, &stack) { return c }
        }
        return nil
    }

    private func visit(_ n: Node, _ state: inout [Node: Int], _ stack: inout [Node]) -> [Node]? {
        state[copy n] = 1
        stack.append(copy n)
        for m in successors(n).sorted() {
            let s = state[m, default: 0]
            if s == 1 {
                let i = stack.firstIndex(of: m)!
                var cycle = Array(stack[i...])
                cycle.append(m)
                return cycle
            }
            if s == 0 {
                if let c = visit(m, &state, &stack) { return c }
            }
        }
        stack.removeLast()
        state[n] = 2
        return nil
    }

    /// Everything `n` depends on, directly or not, sorted.
    public func dependencies(of n: Node) throws(GraphError<Node>) -> [Node] {
        if !nodes.contains(n) { throw GraphError.missing(n) }
        var seen: Set<Node> = []
        var work = [n]
        while let x = work.popLast() {
            for m in successors(x) {
                if !seen.contains(m) {
                    seen.insert(copy m)
                    work.append(m)
                }
            }
        }
        return seen.sorted()
    }

    /// Everything that depends on `n`, directly or not, sorted.
    public func dependents(of n: Node) -> [Node] {
        var seen: Set<Node> = []
        var work = [n]
        while let x = work.popLast() {
            for m in predecessors(x) {
                if !seen.contains(m) {
                    seen.insert(copy m)
                    work.append(m)
                }
            }
        }
        return seen.sorted()
    }

    /// Groups nodes into layers that can run in parallel: layer k holds the nodes whose longest
    /// dependency chain has length k.
    public func layers() throws(GraphError<Node>) -> [[Node]] {
        let order = try topologicalOrder()
        var depth: [Node: Int] = [:]
        var result: [[Node]] = []
        for n in order {
            var d = 0
            for m in successors(n) {
                d = max(d, depth[m]! + 1)
            }
            depth[copy n] = d
            while result.count <= d { result.append([]) }
            result[d].append(n)
        }
        return result.map { $0.sorted() }
    }
}

/// One NFA state. `split` states have two epsilon edges; `save` records a group boundary.
enum Edge {
    case char(Character)
    case any
    case set(CharSet)
    case split(Int, Int)
    case jump(Int)
    case save(Int)
    case assertStart
    case assertEnd
    case match
}

struct Program {
    var edges: [Edge] = []
    var groups = 0

    /// Appends an instruction and returns its address.
    mutating func emit(_ e: Edge) -> Int {
        edges.append(e)
        return edges.count - 1
    }

    mutating func patch(_ at: Int, _ e: Edge) {
        edges[at] = e
    }

    var count: Int { edges.count }
}

/// Compiles the syntax tree to a list of instructions, in the style of Pike's VM.
func compile(_ root: Node, groups: Int) -> Program {
    var p = Program()
    p.groups = groups
    _ = p.emit(.save(0))
    gen(root, &p)
    _ = p.emit(.save(1))
    _ = p.emit(.match)
    return p
}

private func gen(_ n: Node, _ p: inout Program) {
    switch n {
    case .empty:
        break
    case .char(let c):
        _ = p.emit(.char(c))
    case .any:
        _ = p.emit(.any)
    case .set(let s):
        _ = p.emit(.set(s))
    case .start:
        _ = p.emit(.assertStart)
    case .end:
        _ = p.emit(.assertEnd)
    case .concat(let parts):
        for part in parts { gen(part, &p) }
    case .alt(let options):
        // split L1, next ; L1: a ; jump end ; next: split L2, next2 ; ...
        var jumps: [Int] = []
        for (i, o) in options.enumerated() {
            if i == options.count - 1 {
                gen(o, &p)
            } else {
                let split = p.emit(.jump(-1))
                gen(o, &p)
                jumps.append(p.emit(.jump(-1)))
                p.patch(split, .split(split + 1, p.count))
            }
        }
        for j in jumps { p.patch(j, .jump(p.count)) }
    case .star(let inner):
        let split = p.emit(.jump(-1))
        gen(inner, &p)
        _ = p.emit(.jump(split))
        p.patch(split, .split(split + 1, p.count))
    case .plus(let inner):
        let start = p.count
        gen(inner, &p)
        _ = p.emit(.split(start, p.count + 1))
    case .optional(let inner):
        let split = p.emit(.jump(-1))
        gen(inner, &p)
        p.patch(split, .split(split + 1, p.count))
    case .group(let i, let inner):
        _ = p.emit(.save(2 * i))
        gen(inner, &p)
        _ = p.emit(.save(2 * i + 1))
    }
}

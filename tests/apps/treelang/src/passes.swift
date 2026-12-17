/// Folds constant arithmetic: `(2 * 3) + x` becomes `6 + x`; `x * 1` becomes `x`.
func fold(_ node: Node) -> Node {
    if let b = node as? Binary {
        let l = fold(b.left)
        let r = fold(b.right)
        if let a = l as? Literal, let c = r as? Literal {
            switch b.op {
            case "+": return Literal(a.value + c.value)
            case "-": return Literal(a.value - c.value)
            case "*": return Literal(a.value * c.value)
            case "/" where c.value != 0: return Literal(a.value / c.value)
            default: break
            }
        }
        if b.op == "*", let one = r as? Literal, one.value == 1 { return l }
        if b.op == "+", let zero = r as? Literal, zero.value == 0 { return l }
        if b.op == "*", let zero = l as? Literal, zero.value == 0 { return Literal(0) }
        return Binary(b.op, l, r)
    }
    if let n = node as? Negate {
        let inner = fold(n.operand)
        if let lit = inner as? Literal { return Literal(-lit.value) }
        return Negate(inner)
    }
    if let l = node as? LetIn {
        return LetIn(l.name, fold(l.value), fold(l.body))
    }
    if let c = node as? IfThen {
        return IfThen(fold(c.condition), fold(c.then), fold(c.otherwise))
    }
    if let f = node as? Lambda {
        return Lambda(f.params, fold(f.body))
    }
    if let call = node as? Call {
        return Call(fold(call.callee), call.args.map { fold($0) })
    }
    return node
}

/// The names a tree reads that it does not bind itself.
func freeNames(_ node: Node, bound: borrowing Set<String> = []) -> Set<String> {
    switch node {
    case let v as Variable:
        return bound.contains(v.name) || v.name == "true" || v.name == "false" ? [] : [v.name]
    case let b as Binary:
        return freeNames(b.left, bound: bound).union(freeNames(b.right, bound: bound))
    case let n as Negate:
        return freeNames(n.operand, bound: bound)
    case let l as LetIn:
        var inner = copy bound
        inner.insert(l.name)
        return freeNames(l.value, bound: inner).union(freeNames(l.body, bound: inner))
    case let c as IfThen:
        return freeNames(c.condition, bound: bound)
            .union(freeNames(c.then, bound: bound))
            .union(freeNames(c.otherwise, bound: bound))
    case let f as Lambda:
        return freeNames(f.body, bound: bound.union(f.params))
    case let call as Call:
        return call.args.reduce(freeNames(call.callee, bound: bound)) { $0.union(freeNames($1, bound: bound)) }
    default:
        return []
    }
}

/// Counts the nodes of each kind.
func census(_ node: Node, into counts: inout [String: Int]) {
    let kind: String
    switch node {
    case is Literal: kind = "literal"
    case is Variable: kind = "variable"
    case is Binary, is Negate: kind = "arithmetic"
    case is LetIn: kind = "let"
    case is IfThen: kind = "if"
    case is Lambda: kind = "lambda"
    default: kind = "call"
    }
    counts[kind, default: 0] += 1
    if let b = node as? Binary {
        census(b.left, into: &counts)
        census(b.right, into: &counts)
    } else if let n = node as? Negate {
        census(n.operand, into: &counts)
    } else if let l = node as? LetIn {
        census(l.value, into: &counts)
        census(l.body, into: &counts)
    } else if let c = node as? IfThen {
        census(c.condition, into: &counts)
        census(c.then, into: &counts)
        census(c.otherwise, into: &counts)
    } else if let f = node as? Lambda {
        census(f.body, into: &counts)
    } else if let call = node as? Call {
        census(call.callee, into: &counts)
        for a in call.args { census(a, into: &counts) }
    }
}

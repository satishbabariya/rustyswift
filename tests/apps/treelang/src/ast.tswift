/// The syntax tree: one class per kind of node.
class Node: CustomStringConvertible {
    var description: String { "?" }
    /// How many nodes this tree has.
    var size: Int { 1 }
}

final class Literal: Node {
    let value: Int
    init(_ value: Int) { self.value = value }
    override var description: String { "\(value)" }
}

final class Variable: Node {
    let name: String
    init(_ name: String) { self.name = name }
    override var description: String { name }
}

final class Binary: Node {
    let op: String
    let left: Node
    let right: Node
    init(_ op: String, _ left: Node, _ right: Node) {
        self.op = op
        self.left = left
        self.right = right
    }
    override var description: String { "(\(left) \(op) \(right))" }
    override var size: Int { 1 + left.size + right.size }
}

final class Negate: Node {
    let operand: Node
    init(_ operand: Node) { self.operand = operand }
    override var description: String { "-\(operand)" }
    override var size: Int { 1 + operand.size }
}

final class LetIn: Node {
    let name: String
    let value: Node
    let body: Node
    init(_ name: String, _ value: Node, _ body: Node) {
        self.name = name
        self.value = value
        self.body = body
    }
    override var description: String { "let \(name) = \(value) in \(body)" }
    override var size: Int { 1 + value.size + body.size }
}

final class IfThen: Node {
    let condition: Node
    let then: Node
    let otherwise: Node
    init(_ condition: Node, _ then: Node, _ otherwise: Node) {
        self.condition = condition
        self.then = then
        self.otherwise = otherwise
    }
    override var description: String { "if \(condition) then \(then) else \(otherwise)" }
    override var size: Int { 1 + condition.size + then.size + otherwise.size }
}

final class Lambda: Node {
    let params: [String]
    let body: Node
    init(_ params: [String], _ body: Node) {
        self.params = params
        self.body = body
    }
    override var description: String { "fn(\(params.joined(separator: ", "))) -> \(body)" }
    override var size: Int { 1 + body.size }
}

final class Call: Node {
    let callee: Node
    let args: [Node]
    init(_ callee: Node, _ args: [Node]) {
        self.callee = callee
        self.args = args
    }
    override var description: String {
        "\(callee)(\(args.map { $0.description }.joined(separator: ", ")))"
    }
    override var size: Int { args.reduce(1 + callee.size) { $0 + $1.size } }
}

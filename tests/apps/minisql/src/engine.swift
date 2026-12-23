enum Value: Hashable, Comparable, CustomStringConvertible {
    case null
    case number(Double)
    case text(String)
    case bool(Bool)

    var description: String {
        switch self {
        case .null: return "NULL"
        case .number(let d): return formatNumber(d)
        case .text(let s): return s
        case .bool(let b): return b ? "true" : "false"
        }
    }

    var sqlText: String {
        if case .text(let s) = self { return "'\(s)'" }
        return description
    }

    var isTruthy: Bool {
        switch self {
        case .bool(let b): return b
        case .number(let d): return d != 0
        case .text(let s): return !s.isEmpty
        case .null: return false
        }
    }

    var number: Double? {
        if case .number(let d) = self { return d }
        return nil
    }

    private var rank: Int {
        switch self {
        case .null: return 0
        case .bool: return 1
        case .number: return 2
        case .text: return 3
        }
    }

    static func < (a: Value, b: Value) -> Bool {
        switch (a, b) {
        case let (.number(x), .number(y)): return x < y
        case let (.text(x), .text(y)): return x < y
        case let (.bool(x), .bool(y)): return !x && y
        default: return a.rank < b.rank
        }
    }
}

typealias Row = [String: Value]

struct Table {
    let name: String
    let columns: [String]
    var rows: [Row]

    init(name: String, columns: [String], _ data: [[Value]]) {
        self.name = name
        self.columns = columns
        rows = data.map { vals in
            Dictionary(uniqueKeysWithValues: zip(columns, vals))
        }
    }
}

/// `%` matches any run of characters, `_` any one character.
func like(_ s: String, _ pattern: String) -> Bool {
    let t = Array(s), p = Array(pattern)
    func go(_ i: Int, _ j: Int) -> Bool {
        if j == p.count { return i == t.count }
        if p[j] == "%" { return go(i, j + 1) || (i < t.count && go(i + 1, j)) }
        guard i < t.count else { return false }
        return (p[j] == "_" || p[j] == t[i]) && go(i + 1, j + 1)
    }
    return go(0, 0)
}

struct Engine {
    private var tables: [String: Table] = [:]

    mutating func add(_ t: Table) { tables[t.name] = t }

    func eval(_ e: Expr, _ row: Row, group: [Row] = []) throws(SQLError) -> Value {
        switch e {
        case .column(let c):
            guard let v = row[c] else { throw SQLError(message: "no column \(c)", offset: 0) }
            return v
        case .literal(let v):
            return v
        case let .isNull(inner, negated):
            let isNull = try eval(inner, row, group: group) == .null
            return .bool(isNull != negated)
        case let .unary(op, inner):
            let v = try eval(inner, row, group: group)
            if op == "NOT" { return .bool(!v.isTruthy) }
            guard let d = v.number else { return .null }
            return .number(-d)
        case let .aggregate(f, arg):
            return try aggregate(f, arg, group)
        case let .binary(op, l, r):
            let a = try eval(l, row, group: group)
            if op == "AND" && !a.isTruthy { return .bool(false) }
            if op == "OR" && a.isTruthy { return .bool(true) }
            let b = try eval(r, row, group: group)
            switch (op, a, b) {
            case ("AND", _, _), ("OR", _, _): return .bool(b.isTruthy)
            case (_, .null, _), (_, _, .null): return .null
            case ("=", _, _): return .bool(a == b)
            case ("!=", _, _): return .bool(a != b)
            case ("<", _, _): return .bool(a < b)
            case ("<=", _, _): return .bool(a <= b)
            case (">", _, _): return .bool(a > b)
            case (">=", _, _): return .bool(a >= b)
            case let ("LIKE", .text(s), .text(p)): return .bool(like(s, p))
            case let ("+", .number(x), .number(y)): return .number(x + y)
            case let ("+", .text(x), _): return .text(x + b.description)
            case let ("-", .number(x), .number(y)): return .number(x - y)
            case let ("*", .number(x), .number(y)): return .number(x * y)
            case let ("/", .number(x), .number(y)) where y != 0: return .number(x / y)
            case let ("%", .number(x), .number(y)) where y != 0: return .number(x.truncatingRemainder(dividingBy: y))
            case ("/", _, _), ("%", _, _): return .null
            default: throw SQLError(message: "cannot apply \(op) to \(a.sqlText) and \(b.sqlText)", offset: 0)
            }
        }
    }

    private func aggregate(_ f: String, _ arg: Expr?, _ group: [Row]) throws(SQLError) -> Value {
        guard let arg else { return .number(Double(group.count)) }
        var values: [Value] = []
        for r in group {
            let v = try eval(arg, r)
            if v != .null { values.append(v) }
        }
        switch f {
        case "COUNT": return .number(Double(values.count))
        case "MIN": return values.min() ?? .null
        case "MAX": return values.max() ?? .null
        default:
            let nums = values.compactMap(\.number)
            guard !nums.isEmpty else { return .null }
            let sum = nums.reduce(0, +)
            return .number(f == "SUM" ? sum : sum / Double(nums.count))
        }
    }

    func run(_ sql: String) throws(SQLError) -> (columns: [String], rows: [[Value]]) {
        var lexer = Lexer(sql)
        var parser = Parser(try lexer.tokens())
        let q = try parser.query()
        guard let table = tables[q.table] else { throw SQLError(message: "no table \(q.table)", offset: 0) }
        var rows: [Row] = []
        for r in table.rows {
            if let f = q.filter, !(try eval(f, r).isTruthy) { continue }
            rows.append(r)
        }
        let items = q.star ? table.columns.map { SelectItem(expr: .column($0), alias: nil) } : q.items
        let grouped = !q.groupBy.isEmpty || items.contains { $0.expr.hasAggregate }

        // each output row keeps a representative input row (for ORDER BY) and its group
        var output: [(values: [Value], row: Row, group: [Row])] = []
        if grouped {
            let groups = Dictionary(grouping: rows) { r in q.groupBy.map { r[$0] ?? .null } }
            for key in groups.keys.sorted(by: { $0.lexicographicallyPrecedes($1) }) {
                let members = groups[key]!
                let rep = members[0]
                var vals: [Value] = []
                for it in items { vals.append(try eval(it.expr, rep, group: members)) }
                output.append((vals, rep, members))
            }
        } else {
            for r in rows {
                var vals: [Value] = []
                for it in items { vals.append(try eval(it.expr, r)) }
                output.append((vals, r, [r]))
            }
        }

        if !q.orderBy.isEmpty {
            // the sort keys, computed once per row; an alias of a select item orders by its value
            var keyed: [([Value], Int)] = []
            for (n, o) in output.enumerated() {
                var keys: [Value] = []
                for (e, _) in q.orderBy {
                    if case .column(let c) = e, let k = items.firstIndex(where: { $0.alias == c }) {
                        keys.append(o.values[k])
                    } else {
                        keys.append(try eval(e, o.row, group: o.group))
                    }
                }
                keyed.append((keys, n))
            }
            keyed.sort { a, b in
                for (k, spec) in q.orderBy.enumerated() where a.0[k] != b.0[k] {
                    return spec.ascending ? a.0[k] < b.0[k] : a.0[k] > b.0[k]
                }
                return a.1 < b.1
            }
            output = keyed.map { output[$0.1] }
        }
        if let n = q.limit { output = Array(output.prefix(n)) }
        return (items.map(\.name), output.map(\.values))
    }
}

func render(_ result: (columns: [String], rows: [[Value]])) -> String {
    let cells = [result.columns] + result.rows.map { $0.map(\.description) }
    let widths = result.columns.indices.map { c in cells.map { $0[c].count }.max() ?? 0 }
    func line(_ r: [String]) -> String {
        zip(r, widths).map { $0 + String(repeating: " ", count: $1 - $0.count) }.joined(separator: " | ")
    }
    var out = [line(result.columns), widths.map { String(repeating: "-", count: $0) }.joined(separator: "-+-")]
    out += result.rows.map { line($0.map(\.description)) }
    return out.joined(separator: "\n")
}

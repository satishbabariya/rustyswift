// A tiny spreadsheet: cells hold numbers or formulas (references, sums over ranges, binary
// arithmetic), evaluation order comes from a topological sort of the dependency graph, and
// cycles and bad references are reported instead of crashing.
// Ownership: the evaluator reads the value table as a `borrowing` parameter (valid Swift 5.9+).
indirect enum Formula {
    case number(Int)
    case ref(String)
    case sum(String, String)
    case binary(Character, Formula, Formula)
}

enum SheetError: Error, Equatable {
    case cycle([String])
    case badRef(String)
}

func column(_ name: borrowing String) -> Character { name.first! }
func rowNumber(_ name: borrowing String) -> Int { Int(name.dropFirst())! }

func cellsInRange(_ from: String, _ to: String) -> [String] {
    var out: [String] = []
    let c0 = column(from).asciiValue!
    let c1 = column(to).asciiValue!
    for c in c0...c1 {
        for r in rowNumber(from)...rowNumber(to) {
            out.append(String(Character(UnicodeScalar(c))) + String(r))
        }
    }
    return out
}

func dependencies(_ f: Formula) -> [String] {
    switch f {
    case .number: return []
    case .ref(let name): return [name]
    case .sum(let a, let b): return cellsInRange(a, b)
    case .binary(_, let l, let r): return dependencies(l) + dependencies(r)
    }
}

struct Sheet {
    var cells: [String: Formula] = [:]

    private func visit(_ name: String, _ state: inout [String: Int], _ path: inout [String],
                       _ result: inout [String]) throws {
        if state[copy name] == 2 { return }
        if state[copy name] == 1 {
            let start = path.firstIndex(of: name)!
            throw SheetError.cycle(Array(path[start...]) + [copy name])
        }
        guard let f = cells[copy name] else { throw SheetError.badRef(copy name) }
        state[copy name] = 1
        path.append(copy name)
        for d in dependencies(f) {
            try visit(copy d, &state, &path, &result)
        }
        path.removeLast()
        state[copy name] = 2
        result.append(name)
    }

    func order() throws -> [String] {
        var state: [String: Int] = [:]   // 1 = visiting, 2 = done
        var result: [String] = []
        var path: [String] = []
        for name in cells.keys.sorted() {
            try visit(name, &state, &path, &result)
        }
        return result
    }

    private func eval(_ f: Formula, _ values: borrowing [String: Int]) -> Int {
        switch f {
        case .number(let n): return n
        case .ref(let name): return values[name]!
        case .sum(let a, let b): return cellsInRange(a, b).reduce(0) { $0 + values[$1]! }
        case .binary(let op, let l, let r):
            let x = eval(l, values)
            let y = eval(r, values)
            switch op {
            case "+": return x + y
            case "-": return x - y
            case "*": return x * y
            default: return y == 0 ? 0 : x / y
            }
        }
    }

    func evaluate() throws -> [String: Int] {
        var values: [String: Int] = [:]
        for name in try order() {
            values[copy name] = eval(cells[name]!, values)
        }
        return values
    }
}

var sheet = Sheet()
sheet.cells["A1"] = .number(10)
sheet.cells["A2"] = .number(20)
sheet.cells["A3"] = .number(30)
sheet.cells["B1"] = .sum("A1", "A3")
sheet.cells["B2"] = .binary("*", .ref("B1"), .number(2))
sheet.cells["B3"] = .binary("-", .ref("B2"), .binary("/", .ref("A3"), .ref("A1")))
sheet.cells["C1"] = .sum("A1", "B3")

func report(_ s: borrowing Sheet) {
    do {
        let order = try s.order()
        print("order:", order.joined(separator: " "))
        let values = try s.evaluate()
        print(values.keys.sorted().map { "\($0)=\(values[$0]!)" }.joined(separator: " "))
    } catch SheetError.cycle(let path) {
        print("cycle:", path.joined(separator: " -> "))
    } catch SheetError.badRef(let name) {
        print("bad reference:", name)
    } catch {
        print("other error")
    }
}

report(sheet)
sheet.cells["A1"] = .number(1)
report(sheet)
sheet.cells["A2"] = .ref("C1")
report(sheet)
sheet.cells["A2"] = .ref("Z9")
report(sheet)
sheet.cells["A2"] = .binary("+", .ref("A1"), .number(5))
report(sheet)
print(cellsInRange("A1", "B2"), dependencies(sheet.cells["B3"]!))

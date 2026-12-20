// A tiny SQL engine: a lexer, a recursive-descent parser into an indirect enum,
// and an evaluator with filtering, grouping, aggregates, ordering and limits.

var engine = Engine()
engine.add(Table(name: "employees", columns: ["name", "dept", "salary", "age", "manager"], [
    [.text("Ada"), .text("eng"), .number(185), .number(36), .null],
    [.text("Brook"), .text("eng"), .number(142), .number(29), .text("Ada")],
    [.text("Cyd"), .text("eng"), .number(120), .number(24), .text("Ada")],
    [.text("Dana"), .text("sales"), .number(98), .number(41), .null],
    [.text("Eve"), .text("sales"), .number(87.5), .number(33), .text("Dana")],
    [.text("Finn"), .text("ops"), .number(76), .number(52), .null],
    [.text("Gail"), .text("ops"), .number(81), .number(27), .text("Finn")],
    [.text("Hugo"), .text("eng"), .number(131), .number(31), .text("Ada")],
]))
engine.add(Table(name: "depts", columns: ["dept", "floor", "budget"], [
    [.text("eng"), .number(3), .number(900)],
    [.text("sales"), .number(1), .number(300)],
    [.text("ops"), .number(2), .number(250)],
]))

let queries = [
    "SELECT * FROM depts ORDER BY floor",
    "SELECT name, salary FROM employees WHERE dept = 'eng' AND salary > 125 ORDER BY salary DESC",
    "select name, age from employees where name like '%a%' or age >= 50 order by age",
    "SELECT dept, COUNT(*) AS n, AVG(salary) AS mean, MAX(age) AS oldest FROM employees GROUP BY dept ORDER BY n DESC, dept",
    "SELECT name, salary * 12 AS yearly FROM employees WHERE manager IS NULL ORDER BY yearly DESC LIMIT 2",
    "SELECT manager, COUNT(*) AS reports FROM employees WHERE manager IS NOT NULL GROUP BY manager ORDER BY reports DESC",
    "SELECT COUNT(*), SUM(salary), MIN(name) FROM employees WHERE NOT (dept = 'eng')",
    "SELECT name, -age + 100 AS left, age % 10 AS digit FROM employees WHERE age < 30 ORDER BY name",
    "SELECT name FROM employees WHERE salary > 'x'",
    "SELECT name FROM staff",
    "SELECT name, FROM employees",
    "SELECT name FROM employees WHERE name = 'Ada",
    "SELECT name FROM employees LIMIT x",
    "SELECT name FROM employees WHERE age ? 3",
]

for (n, sql) in queries.enumerated() {
    print("[\(n + 1)] \(sql)")
    do {
        let result = try engine.run(sql)
        print(render(result))
        print("(\(result.rows.count) row\(result.rows.count == 1 ? "" : "s"))")
    } catch {
        print(error)
    }
    print("")
}

// the parser on its own: precedence and printing
let exprs = ["1 + 2 * 3 - 4", "NOT a = 1 OR b < 2 AND c IS NOT NULL", "-(x + 1) * 2", "COUNT(*) + SUM(a * b)"]
for text in exprs {
    var lexer = Lexer(text)
    do {
        var p = Parser(try lexer.tokens())
        let e = try p.expression()
        print("\(text)  =>  \(e)  aggregate: \(e.hasAggregate)")
    } catch {
        print("\(text)  =>  \(error)")
    }
}
print(like("hello", "h%o"), like("hello", "h_llo"), like("hello", "%x%"), like("", "%"))
let sorted = [Value.text("b"), .number(2), .null, .bool(true), .number(-1), .text("a")].sorted()
print(sorted.map(\.sqlText).joined(separator: " "))

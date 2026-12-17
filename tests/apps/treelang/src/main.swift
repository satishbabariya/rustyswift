let programs = [
    "1 + 2 * 3",
    "(1 + 2) * 3 - -4",
    "let x = 5 in x * x + 1",
    "let sq = fn(n) -> n * n in sq(7) + sq(2)",
    "let fact = fn(n) -> if n <= 1 then 1 else n * fact(n - 1) in fact(10)",
    "let fib = fn(n) -> if n < 2 then n else fib(n - 1) + fib(n - 2) in fib(15)",
    "let add = fn(a) -> fn(b) -> a + b in let inc = add(1) in inc(41)",
    "let k = 2 * 3 + 0 in k * 1 + y",
    "10 / (5 - 5)",
    "let f = fn(a, b) -> a in f(1)",
    "if 1 then 2 else 3",
    "let loop = fn(n) -> loop(n + 1) in loop(0)",
    "1 + * 2",
    "let x = 3 in x $ 2",
]

let interpreter = Interpreter(maxDepth: 50)
for source in borrow programs {
    print("> \(source)")
    do {
        let tree = try Parser(tokens: try tokenize(source)).parseProgram()
        let folded = fold(copy tree)
        if folded.description != tree.description {
            print("  folded: \(folded)")
        }
        let free = freeNames(copy folded)
        if !free.isEmpty {
            print("  free names: \(free.sorted().joined(separator: ", "))")
        }
        let before = interpreter.steps
        let value = try interpreter.eval(copy folded, nil)
        print("  = \(value)  [\(interpreter.steps - before) steps, \(folded.size) nodes]")
    } catch let error as LexError {
        print("  lex error: \(error)")
    } catch let error as ParseError {
        print("  parse error: \(error)")
    } catch let error as EvalError {
        print("  error: \(error)")
    } catch {
        print("  unexpected: \(error)")
    }
}

var counts: [String: Int] = [:]
for source in programs.prefix(7) {
    if let tokens = try? tokenize(source), let tree = try? Parser(tokens: tokens).parseProgram() {
        census(tree, into: &counts)
    }
}
print("census:", counts.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: " "))
print("total steps:", interpreter.steps)

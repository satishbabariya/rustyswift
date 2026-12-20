// A tour of the language: tokens, syntax trees, then programs run one after another in one
// interpreter (so later programs see earlier definitions), and programs that fail.

func show(_ title: String) {
    print("== \(title)")
}

show("tokens")
var lexer = Lexer("let sq = fn(x) -> x * x; # squares\nsq(3.5) ++ \"!\"")
do {
    let tokens = try lexer.tokenize()
    print(tokens.map { "\($0.0)@\($0.1)" }.joined(separator: " "))
} catch {
    print(error)
}

show("syntax trees")
for src in ["1 + 2 * 3 - 4", "-x * (y + 1) <= 10 and not done", "fn(a, b) -> if a < b then a else b", "f(1)(2, g(3))", "{ let t = 1; t + 1 }"] {
    var lx = Lexer(src)
    do {
        var p = Parser(tokens: try lx.tokenize())
        print(src, "=>", try p.expression())
    } catch {
        print(src, "=>", error)
    }
}

let interp = Interpreter(maxDepth: 64)

let programs: [(String, String)] = [
    ("arithmetic", """
    let a = 7;
    let b = 2;
    print(a + b, a - b, a * b, a / b, a % b);
    print(-a + 0.5, (a + b) * (a - b))
    """),
    ("recursion", """
    let fact = fn(n) -> if n <= 1 then 1 else n * fact(n - 1);
    let fib = fn(n) -> if n < 2 then n else fib(n - 1) + fib(n - 2);
    print("fact(10) =", fact(10));
    print("fib(15) =", fib(15));
    fact
    """),
    ("closures", """
    let makeCounter = fn() -> {
        let count = 0;
        fn() -> { count = count + 1; count }
    };
    let c1 = makeCounter();
    let c2 = makeCounter();
    c1(); c1();
    print("c1:", c1(), "c2:", c2());
    let adder = fn(n) -> fn(x) -> x + n;
    let add5 = adder(5);
    print(add5(10), adder(1)(1))
    """),
    ("higher-order", """
    let map = fn(f, xs) -> if len(xs) == 0 then list() else cons(f(head(xs)), map(f, tail(xs)));
    let filter = fn(p, xs) -> if len(xs) == 0 then list()
        else if p(head(xs)) then cons(head(xs), filter(p, tail(xs))) else filter(p, tail(xs));
    let fold = fn(f, acc, xs) -> if len(xs) == 0 then acc else fold(f, f(acc, head(xs)), tail(xs));
    let range = fn(a, b) -> if a >= b then list() else cons(a, range(a + 1, b));
    let nums = range(1, 11);
    print(map(fn(x) -> x * x, nums));
    print(filter(fn(x) -> x % 3 == 0, nums));
    print("sum", fold(fn(a, x) -> a + x, 0, nums));
    let compose = fn(f, g) -> fn(x) -> f(g(x));
    let inc = fn(x) -> x + 1;
    print(compose(inc, compose(inc, inc))(0), map(compose(str, inc), list(1, 2)))
    """),
    ("strings and lists", """
    let greet = fn(name) -> "hello, " ++ name ++ "!";
    print(greet("world"), len(greet("x")));
    print(list(1, "two", true, nil, list(3)) ++ list(4));
    print(type(1), type("s"), type(nil), type(greet), type(print), type(list()));
    print("a" < "b", list(1, 2) == list(1, 2), greet == greet, 1 == "1")
    """),
    ("scopes", """
    let x = 1;
    let shadow = { let x = 2; { let x = 3; x } + x };
    print("shadow", shadow, "x", x);
    let setOuter = fn() -> { x = x + 100; x };
    print(setOuter(), x);
    print(true and "yes", false or "fallback", nil or 0, 1 and nil)
    """),
]

for (name, src) in programs {
    show(name)
    do {
        let result = try interp.run(src)
        for line in interp.takeOutput() { print(line) }
        if case .null = result {} else { print("=>", result) }
    } catch {
        for line in interp.takeOutput() { print(line) }
        print("error:", error)
    }
}

show("errors")
let failing = [
    "undefinedName + 1",
    "1 + \"a\" * 2",
    "let f = fn(a, b) -> a; f(1)",
    "len(1, 2)",
    "let d = 1 / 0",
    "let loop = fn(n) -> loop(n + 1); loop(0)",
    "(5)(1)",
    "print(\"before\"); error(\"boom\")",
    "let s = \"open",
    "let = 3",
    "1 + $",
    "if 1 then 2",
    "nope = 3",
]
for src in failing {
    do {
        let v = try interp.run(src)
        print("ok?", v)
    } catch let e as RuntimeError {
        let out = interp.takeOutput()
        if out.isEmpty {
            print("runtime:", e)
        } else {
            print("runtime:", e, "(printed \(out))")
        }
    } catch let e as ParseError {
        print(e)
    } catch let e as LexError {
        print(e)
    } catch {
        print("other:", error)
    }
}

show("globals")
print(interp.globals.names.joined(separator: " "))
print("calls:", interp.calls)

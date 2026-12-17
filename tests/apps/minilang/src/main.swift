let programs: [(String, String)] = [
    ("arithmetic", """
print(1 + 2 * 3, (1 + 2) * 3, 7 % 3, 10 / 4, -2 * -3);
print("a" + "b", "n=" + 42, 1 < 2, 2 <= 1, "x" == "x", not true);
print(1 == 1 and 2 == 2, nil or "default", false and missing);
"""),
    ("functions and recursion", """
fn fib(n) {
  if n < 2 { return n; }
  return fib(n - 1) + fib(n - 2);
}
let out = [];
let i = 0;
while i < 15 { push(out, fib(i)); i = i + 1; }
print(out);
fn fact(n) { if n <= 1 { return 1; } else { return n * fact(n - 1); } }
print("20! =", fact(20));
"""),
    ("closures", """
fn counter() {
  let n = 0;
  return fn() { n = n + 1; return n; };
}
let a = counter();
let b = counter();
a(); a();
print(a(), b());
fn compose(f, g) { return fn(x) { return f(g(x)); }; }
let inc = fn(x) { return x + 1; };
let dbl = fn(x) { return x * 2; };
print(compose(inc, dbl)(5), compose(dbl, inc)(5));
fn map(xs, f) { let r = []; let i = 0; while i < len(xs) { push(r, f(xs[i])); i = i + 1; } return r; }
fn filter(xs, f) { let r = []; let i = 0; while i < len(xs) { if f(xs[i]) { push(r, xs[i]); } i = i + 1; } return r; }
fn reduce(xs, init, f) { let acc = init; let i = 0; while i < len(xs) { acc = f(acc, xs[i]); i = i + 1; } return acc; }
let sq = map(range(10), fn(x) { return x * x; });
print(sq);
print(filter(sq, fn(x) { return x % 2 == 0; }));
print(reduce(sq, 0, fn(a, x) { return a + x; }));
"""),
    ("lists and strings", """
let xs = [3, 1, 4, 1, 5, 9, 2, 6];
fn sort(xs) {
  let n = len(xs);
  let i = 1;
  while i < n {
    let j = i;
    while j > 0 and xs[j - 1] > xs[j] {
      let t = xs[j]; xs[j] = xs[j - 1]; xs[j - 1] = t;
      j = j - 1;
    }
    i = i + 1;
  }
  return xs;
}
let alias = xs;
sort(xs);
print(alias, len(alias));
let s = "rustyswift";
let r = "";
let k = len(s) - 1;
while k >= 0 { r = r + s[k]; k = k - 1; }
print(r, type(r), type(xs), type(sort), type(nil), str(1, "+", 1));
print([1, 2] + [3], 1 == "1", [1] == [1]);
"""),
    ("primes", """
fn primes(limit) {
  let sieve = [];
  let i = 0;
  while i <= limit { push(sieve, true); i = i + 1; }
  let found = [];
  let p = 2;
  while p <= limit {
    if sieve[p] {
      push(found, p);
      let m = p * p;
      while m <= limit { sieve[m] = false; m = m + p; }
    }
    p = p + 1;
  }
  return found;
}
let ps = primes(100);
print(len(ps), "primes below 100, last", ps[len(ps) - 1]);
"""),
    ("runtime errors", """
fn f(x) { return x + 1; }
print("before");
print(f(1, 2));
"""),
    ("undefined variable", "let a = 1;\nprint(a + b);\n"),
    ("type error", "print(\"n\" - 1);"),
    ("index error", "let xs = [1, 2];\nprint(xs[5]);"),
    ("division", "print(1 / 0);"),
    ("deep recursion", "fn down(n) { return down(n + 1); }\ndown(0);"),
    ("infinite loop", "let i = 0;\nwhile true { i = i + 1; }"),
    ("syntax error", "let x = (1 + 2;\n"),
    ("bad assignment", "let x = 1;\n1 = x;"),
    ("lex error", "let x = 1 @ 2;"),
    ("unterminated", "print(\"oops);"),
]

var failed = 0
for (name, source) in borrow programs {
    print("== \(name) ==")
    let interp = Interpreter(stepLimit: 50_000)
    do {
        let tokens = try lex(source)
        var parser = Parser(tokens)
        let program = try parser.program()
        do {
            try interp.run(program)
        } catch {
            for l in interp.output { print(l) }
            throw error
        }
        for l in interp.output { print(l) }
        print("(\(interp.steps) steps)")
    } catch {
        failed += 1
        print("error: \(error)")
    }
}
print("\(programs.count) programs, \(failed) failed")

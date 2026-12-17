// A call whose labels or argument count match no declaration gets Swift's wording, not rustc's
// "cannot find function" for the unmatched name (#327).
// error: missing argument label 'x:' in call
// error: incorrect argument label in call (have 'y:', expected 'x:')
// error: extraneous argument label 'a:' in call
// error: missing argument for parameter #2 in call
// error: extra argument in call
// error: missing argument for parameter 'a' in call
// error: missing argument label 'index:' in call
// error: missing argument label 'size:' in call
// error: incorrect argument labels in call (have 'p:q:', expected 'a:b:')
// error: no exact matches in call to `run`
// error: found candidate `run(fast:)`
// not-error: cannot find function
// not-error: no method named
func sum(x t: Int) -> Int { t }
func pair(_ a: Int, _ b: Int) -> Int { a + b }
func two(a: Int, b: Int = 0) -> Int { a + b }
struct Lexer {
    func at(index i: Int) -> Int { i }
    static func make(size: Int) -> Lexer { Lexer() }
}
func both(a: Int, b: Int) -> Int { a + b }
func run(fast: Bool) {}
func run(slow: Int) {}
print(sum(1))
print(sum(y: 1))
print(pair(a: 1, 2))
print(pair(1))
print(pair(1, 2, 3))
print(two(b: 2))
let l = Lexer()
print(l.at(3))
print(both(p: 1, q: 2))
run(1)
let m = Lexer.make(4)

// Argument label errors where Swift reports them: a label error at the `(` (a lone argument
// missing its label, at the argument), a missing argument at the `)`, an extra one at itself.
// error: argument_label_position.swift:12:8
// error: incorrect argument label in call (have 'm:x:', expected 'm:n:')
// error: argument_label_position.swift:13:9
// error: missing argument label 'm:' in call
// error: argument_label_position.swift:14:13
// error: missing argument for parameter 'n' in call
// error: argument_label_position.swift:15:15
// error: extra argument in call
func f(m: Int, n: Int) -> Int { m + n }
print(f(m: 1, x: 2))
print(g(2))
print(f(m: 1))
print(g(m: 1, 2))
func g(m: Int) -> Int { m }

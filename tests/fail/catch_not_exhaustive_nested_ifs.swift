// error: errors thrown from here are not handled because the enclosing catch is not exhaustive
// (30 nested `if`s: scanned once each, not 2^30 times)
enum E: Error { case bad }
func g(_ n: Int) throws -> Int { if n < 0 { throw E.bad }; return n }
func f(_ x: Int) {
    do {
if x > 29 {
if x > 28 {
if x > 27 {
if x > 26 {
if x > 25 {
if x > 24 {
if x > 23 {
if x > 22 {
if x > 21 {
if x > 20 {
if x > 19 {
if x > 18 {
if x > 17 {
if x > 16 {
if x > 15 {
if x > 14 {
if x > 13 {
if x > 12 {
if x > 11 {
if x > 10 {
if x > 9 {
if x > 8 {
if x > 7 {
if x > 6 {
if x > 5 {
if x > 4 {
if x > 3 {
if x > 2 {
if x > 1 {
if x > 0 {
print(try g(x))
} else { print(0) }
} else { print(1) }
} else { print(2) }
} else { print(3) }
} else { print(4) }
} else { print(5) }
} else { print(6) }
} else { print(7) }
} else { print(8) }
} else { print(9) }
} else { print(10) }
} else { print(11) }
} else { print(12) }
} else { print(13) }
} else { print(14) }
} else { print(15) }
} else { print(16) }
} else { print(17) }
} else { print(18) }
} else { print(19) }
} else { print(20) }
} else { print(21) }
} else { print(22) }
} else { print(23) }
} else { print(24) }
} else { print(25) }
} else { print(26) }
} else { print(27) }
} else { print(28) }
} else { print(29) }
    } catch E.bad { print("bad") }
}
f(3)

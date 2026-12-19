// Custom precedence groups: chains declared in any order, groups between two bounds,
// interpolations, and a custom prefix operator after `await`.
infix operator <>: AdditionPrecedence
func <>(a: Int, b: Int) -> Int { a * b }
print(2 <> 3 + 4, "\(2 <> 3 + 4)")

precedencegroup U { higherThan: AdditionPrecedence lowerThan: MultiplicationPrecedence }
precedencegroup A { higherThan: AdditionPrecedence lowerThan: U }
precedencegroup B { higherThan: A lowerThan: U }
precedencegroup C { higherThan: B lowerThan: U }
precedencegroup D { higherThan: C lowerThan: U }
infix operator ^^: U
infix operator ~~: D
func ^^(a: Int, b: Int) -> Int { a - b }
func ~~(a: Int, b: Int) -> Int { a * 10 + b }
// U binds tighter than D: 1 ~~ (2 ^^ 3)? no: D < U, so (1 ~~ 2) ^^ 3 is wrong; 1 ~~ 2 ^^ 3 = 1 ~~ (2 ^^ 3) = 10 - 1 = 9
print(1 ~~ 2 ^^ 3)

precedencegroup G0 { higherThan: G1 }
precedencegroup G1 { higherThan: G2 }
precedencegroup G2 { higherThan: MultiplicationPrecedence }
infix operator %%: G0
infix operator %^: G2
func %%(a: Int, b: Int) -> Int { a + b }
func %^(a: Int, b: Int) -> Int { a * b }
// G0 tighter than G2: (1 %% 2) %^ 3 = 9; and 2 %^ 1 %% 2 = 2 %^ 3 = 6
print(1 %% 2 %^ 3, 2 %^ 1 %% 2)

prefix operator √
prefix func √(x: Double) -> Double { x.squareRoot() }
func f() async -> Double { await √16.0 }
print(await f())

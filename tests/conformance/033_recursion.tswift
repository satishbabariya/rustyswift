// Recursive functions.
// Ownership: `permutations` reuses `xs` in every iteration, so it says `copy xs` (valid Swift 5.9+).
func fib(_ n: Int) -> Int {
    n < 2 ? n : fib(n - 1) + fib(n - 2)
}
print((0..<15).map { fib($0) })

func power(_ b: Int, _ e: Int) -> Int {
    if e == 0 { return 1 }
    let half = power(b, e / 2)
    return e % 2 == 0 ? half * half : half * half * b
}
print(power(2, 62), power(3, 13))

func gcd(_ a: Int, _ b: Int) -> Int {
    b == 0 ? a : gcd(b, a % b)
}
print(gcd(1071, 462), gcd(17, 5))

func hanoi(_ n: Int, _ from: Character, _ to: Character, _ via: Character, _ moves: inout [String]) {
    if n == 0 { return }
    hanoi(n - 1, from, via, to, &moves)
    moves.append("\(from)->\(to)")
    hanoi(n - 1, via, to, from, &moves)
}
var moves: [String] = []
hanoi(3, "A", "C", "B", &moves)
print(moves.count)
print(moves.joined(separator: " "))

func permutations(_ xs: [Int]) -> [[Int]] {
    if xs.count <= 1 { return [xs] }
    var result: [[Int]] = []
    for i in 0..<xs.count {
        var rest = copy xs
        let head = rest.remove(at: i)
        for p in permutations(rest) {
            result.append([head] + p)
        }
    }
    return result
}
print(permutations([1, 2, 3]))

func digitSum(_ n: Int) -> Int {
    n < 10 ? n : n % 10 + digitSum(n / 10)
}
print(digitSum(987654321))

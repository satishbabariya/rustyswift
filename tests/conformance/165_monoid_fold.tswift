// Generic algorithms over a protocol with a static requirement: a Monoid protocol adopted by a
// sum, a string concatenation and a maximum, with generic fold and fast power functions.
protocol Monoid {
    static var identity: Self { get }
    func combine(_ other: Self) -> Self
}

struct Sum: Monoid {
    var value: Int
    static var identity: Sum { Sum(value: 0) }
    func combine(_ o: Sum) -> Sum {
        Sum(value: value + o.value)
    }
}

struct Concat: Monoid {
    var text: String
    static var identity: Concat { Concat(text: "") }
    func combine(_ o: Concat) -> Concat {
        Concat(text: text + o.text)
    }
}

struct MaxOf: Monoid {
    var value: Int
    static var identity: MaxOf { MaxOf(value: Int.min) }
    func combine(_ o: MaxOf) -> MaxOf {
        MaxOf(value: max(value, o.value))
    }
}

func fold<M: Monoid>(_ xs: [M]) -> M {
    var acc = M.identity
    for x in xs {
        acc = acc.combine(x)
    }
    return acc
}

func power<M: Monoid>(_ x: M, _ n: Int) -> M {
    var result = M.identity
    var base = x
    var k = n
    while k > 0 {
        if k % 2 == 1 {
            result = result.combine(copy base)
        }
        base = base.combine(copy base)
        k /= 2
    }
    return result
}

print(fold([1, 2, 3, 4].map { Sum(value: $0) }).value)
print(fold(["ab", "cd", "e"].map { Concat(text: $0) }).text)
print(fold([3, 9, 2].map { MaxOf(value: $0) }).value, fold([MaxOf]()).value == Int.min)
print(power(Sum(value: 3), 5).value, power(Concat(text: "xy"), 3).text, power(Concat(text: "q"), 0).text.isEmpty)

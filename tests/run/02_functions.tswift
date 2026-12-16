func add(_ a: Int, _ b: Int) -> Int {
    return a + b
}

func greet(person name: String, from city: String = "Zurich") -> String {
    "Hi \(name) from \(city)"
}

func factorial(_ n: Int) -> Int {
    if n <= 1 { return 1 }
    return n * factorial(n - 1)
}

func bump(_ x: inout Int, by step: Int) {
    x += step
}

var counter = 10
bump(&counter, by: 5)
print(add(2, 3))
print(greet(person: "Ada"))
print(greet(person: "Linus", from: "Helsinki"))
print(factorial(10))
print(counter)

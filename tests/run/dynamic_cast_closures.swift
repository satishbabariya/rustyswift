// Functions and closures in an `Any`, cast back to their function type.
let double: (Int) -> Int = { $0 * 2 }
let shout: (String) -> String = { s in s.uppercased() + "!" }

let items: [Any] = [double, 3, shout, { (a: Int, b: Int) in a + b }]
for item in items {
    if let f = item as? (Int) -> Int {
        print("Int -> Int:", f(21))
    } else if let g = item as? (String) -> String {
        print("String -> String:", g("hi"))
    } else if let h = item as? (Int, Int) -> Int {
        print("(Int, Int) -> Int:", h(2, 3))
    } else {
        print("not a function:", item is (Int) -> Int)
    }
}

func call(_ x: Any) -> Int {
    (x as? () -> Int)?() ?? -1
}
print(call({ 42 }), call(7))

let maybe: Any = double
let f = maybe as! (Int) -> Int
print(f(5), maybe is (String) -> String)

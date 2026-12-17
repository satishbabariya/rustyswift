// Value semantics: assignment copies arrays, strings and structs.
struct Wallet {
    var coins: [Int]
}

func addCoin(_ w: inout Wallet, _ c: Int) {
    w.coins.append(c)
}

// Ownership: Swift copies on assignment; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals). The output is the same.
func run() {
    var a = [1, 2, 3]
    var b = copy a
    b.append(4)
    print(a, b)
    var w1 = Wallet(coins: [1, 5])
    var w2 = copy w1
    w2.coins.append(10)
    print(w1.coins, w2.coins)
    addCoin(&w1, 25)
    print(w1.coins.count, w2.coins.count)

    var grid = [[0, 0], [0, 0]]
    var row = grid[0]
    row[0] = 9
    print(grid, row)

    let s1 = "hello"
    var s2 = copy s1
    s2 += " world"
    print(s1, s2)
}

run()

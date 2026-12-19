func make() -> [() -> Int] {
    var total = 0
    let (_, rx) = std.sync.mpsc.channel<Int>()
    var fs: [() -> Int] = []
    fs.append {
        if true { var rx = 0; rx += 1; _ = rx }
        for rx in [1, 2] { var y = rx; y += 1 }
        switch total { case let rx: var q = rx; q += 1 }
        if let rx = Optional(3) { var z = rx; z += 1 }
        total += 1
        return total
    }
    _ = rx
    return fs
}
let f = make()
print(f[0](), f[0]())

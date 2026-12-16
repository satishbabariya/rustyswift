// `_ = consume x` ends the lifetime (#110); an unused capture-list entry is still retained
// (#109); `f!()` borrows the optional closure (#108).
final class Res {
    let name: String
    let v = 42
    init(name: String) { self.name = name }
    deinit { print("deinit \(name)") }
}

func consumeEarly() {
    let r = Res(name: "a")
    _ = consume r
    print("after consume")
    let s = Res(name: "b")
    let _ = consume s
    print("after let _ = consume")
}

func keptByCaptureList() {
    var f: (() -> Int)? = nil
    do {
        let r = Res(name: "c")
        f = { [r] in 42 }
        print("leaving scope")
    }
    print(f!())
    print("before reset")
    f = nil
    print("after reset")
}

func forcedCall() {
    var f: (() -> Int)? = nil
    do {
        let r = Res(name: "d")
        f = { r.v }
    }
    print(f!())
    print(f!() + 1)
    print("before reset")
    f = nil
    print("after reset")
}

consumeEarly()
keptByCaptureList()
forcedCall()
var g: ((Int) -> Int)? = { $0 * 2 }
print(g!(4))
print(g!(5))

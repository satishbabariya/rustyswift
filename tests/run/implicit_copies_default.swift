// Implicit copies are the default: each of these was a use-after-move error in the explicit
// model (tests/fail/{borrow_after_move,class_reference_move,for_loop_borrow,move_suggests_copy,
// switch_partial_move}.swift, which compile with `--no-implicit-copies`).
struct Box2 {
    var v: [Int]
}
func take(_ b: consuming Box2) { print("took", b.v) }
final class Account {
    var balance = 0
}
enum Token { case word(String), end }
func sum(_ v: [Int]) -> Int { v.count }

func moves() {
    let a = Box2(v: [1])
    take(a)            // a copy: `a` is used below
    print(a.v)
}

func references() {
    let a = Account()
    let b = a          // a second reference to the same object
    b.balance += 10
    print(a.balance)
}

func loops() {
    let names = ["a", "b"]
    for x in names { print(x) }   // borrows `names`, which is used below
    print(names.count)
}

func parameters() {
    let xs = [1, 2]
    let n = sum(xs)    // `sum` only reads `v`: it is inferred `borrowing`
    print(n, xs.count)
}

func switches() {
    let t = Token.word("x")
    switch t {
    case .word(let w): print(w)
    case .end: print("end")
    }
    print(t)
}

// explicit spellings keep their meaning
func explicit() {
    let s = "kept"
    let c = copy s
    let d = consume s
    print(c, d)
}

moves()
references()
loops()
parameters()
switches()
explicit()

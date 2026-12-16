enum E { case a, a }
enum F: Int { case x = "s", y }
enum G { case p(Int) }
let g = G.p
let h = G.p()
let i = G.p(1, 2)
let j: G = .q
enum Empty {}
let k: Empty = Empty()
indirect enum L { case cons(Int, L) }
let l = L.cons(1, .cons(2, .cons(3, .nil)))

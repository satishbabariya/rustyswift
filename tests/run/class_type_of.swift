class A { }
class B: A { }
let xs: [A] = [A(), B()]
print(xs[1])
print(type(of: xs[1]), type(of: xs[0]))
let b = B()
print(type(of: b))

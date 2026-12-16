struct Node<T> { var next: Node<T>? }
indirect enum List<T> { case cons(T, List<T>) case nil_ }
func grow<T>(_ x: T, _ n: Int) -> Int { n == 0 ? 0 : grow([x], n - 1) }
print(grow(1, 3))

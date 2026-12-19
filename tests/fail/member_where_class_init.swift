// error: an initializer of a class with a same-type `where` clause on the class's parameters is not supported yet
// not-error: write it on a generic parameter
final class Cell<T> {
    var value: T
    init(value: T) { self.value = value }
    init(number: Int) where T == Int { value = number }
}
print(Cell(number: 1).value)

// #213: an `inout` argument together with other arguments that read the same variable; Swift
// evaluates them before the inout access begins.
func reverse(_ a: inout [Int], _ lo: Int, _ hi: Int) {
    var i = lo
    var j = hi
    while i < j {
        a.swapAt(i, j)
        i += 1
        j -= 1
    }
}
func addTo(_ x: inout Int, _ amount: Int) {
    x += amount
}
func appendCount(_ xs: inout [String], _ n: Int, _ label: String) {
    xs.append("\(label)\(n)")
}
struct Point {
    var x: Int
    var y: Int
}
struct Stack {
    var items: [Int] = []
    func size() -> Int { items.count }
    mutating func pushAll(_ from: inout [Int], keep: Int) {
        while from.count > keep {
            items.append(from.removeLast())
        }
    }
}
var a = [1, 2, 3, 4, 5, 6]
reverse(&a, 1, a.count - 2)
print(a)
reverse(&a, 0, a.firstIndex(of: 6)!)
print(a)
var n = 10
addTo(&n, n * 2)
print(n)
var p = Point(x: 3, y: 4)
addTo(&p.x, p.y + p.x)
print(p.x, p.y)
var counts = [5, 7]
addTo(&counts[0], counts[1])
print(counts)
var names = ["a"]
appendCount(&names, names.count, names[0])
appendCount(&names, names.count * 10, names.last!)
print(names)
var s = Stack()
var src = [1, 2, 3, 4]
s.pushAll(&src, keep: src.count / 2)
print(s.items, src, s.size())

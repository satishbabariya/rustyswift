// An ArraySlice inside a collection, a tuple, an optional or a field prints as
// `ArraySlice([…])`, its debugDescription, as Swift prints it; on its own it prints as `[…]`
struct Window {
    var name: String
    var items: ArraySlice<Int>
}

let a = [10, 20, 30, 40]
let s = a[1..<3]
print(s)
print("\(s)")
debugPrint(s)
print([s, a[0...0]])
print([1: s])
print((s, 1))
let w = Window(name: "mid", items: s)
print(w)
let maybe: ArraySlice<Int>? = a.dropFirst(3)
print(maybe!)
print(String(describing: maybe))
print([a.prefix(2), a.suffix(1)])
print(s.debugDescription)

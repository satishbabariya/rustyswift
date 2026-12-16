// error: borrow of moved value: `a`
struct Box2 {
    var v: [Int]
}
func take(_ b: consuming Box2) {}
let a = Box2(v: [1])
take(a)
print(a.v)

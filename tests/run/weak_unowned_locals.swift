protocol Delegate: AnyObject { func ping() -> String }
final class Impl: Delegate {
    let id: Int
    init(id: Int) { self.id = id }
    func ping() -> String { "pong \(id)" }
}
final class Box { var v = 1; deinit { print("box gone") } }
func describe(_ b: Box?) -> String { b.map { "box \($0.v)" } ?? "empty" }
func runIt() {
    var a: Impl? = Impl(id: 1)
    weak var d: Delegate? = a
    print(d?.ping() ?? "none")
    if let s = d { print("strong", s.ping()) }
    a = nil
    print(d == nil)
    print(d?.ping() ?? "none")
    let b2 = Impl(id: 2)
    d = b2
    guard let s2 = d else { return }
    print(s2.ping())
    var box: Box? = Box()
    weak var wb = box
    let show = { print(describe(wb)) }
    show()
    wb?.v = 5
    print(box!.v)
    print(wb === box)
    box = nil
    show()
    let owner = Impl(id: 7)
    unowned let u = owner
    print(u.ping())
    unowned var u2: Impl = owner
    u2 = b2
    print(u2.id)
    var objs: [Box] = [Box(), Box()]
    weak var first = objs.first
    print(first != nil)
    objs.removeAll()
    print(first == nil)
}
runIt()
final class Session {
    let name: String
    var handlers: [() -> Void] = []
    init(name: String) { self.name = name }
    deinit { print("session \(name) closed") }
}
final class Manager {
    var current: Session?
    func open(_ n: String) -> () -> String {
        let s = Session(name: n)
        current = s
        weak var ws = s
        return { ws?.name ?? "closed" }
    }
}
let m = Manager()
let status = m.open("a")
print(status())
m.current = nil
print(status())
var top: Session? = Session(name: "top")
weak var wt = top
print(wt?.name ?? "-")
top = nil
print(wt?.name ?? "-")

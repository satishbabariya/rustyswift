// A diagnostic about an overloaded method names it as written, not by its Rust name (#317).
actor Store {
    var items: [String] = []
    func add(_ x: String) { items.append(x) }
    func add(_ x: Int) { items.append(String(x)) }
}
func run() async {
    let s = Store()
    s.add(2)
}
// error: calls to instance method 'add(_:)' from outside of its actor context
// not-error: _ts

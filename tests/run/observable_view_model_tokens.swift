// observer pattern with closures, removal by token, generic Observable<T>
final class Observable<T> {
    typealias Token = Int
    private var observers: [Token: (T, T) -> Void] = [:]
    private var nextToken = 0
    var value: T { didSet { observers.keys.sorted().forEach { observers[$0]?(oldValue, value) } } }
    init(_ v: T) { value = v }
    @discardableResult func observe(_ f: @escaping (T, T) -> Void) -> Token { nextToken += 1; observers[nextToken] = f; return nextToken }
    func remove(_ t: Token) { observers[t] = nil }
}
final class ViewModel {
    let count = Observable(0)
    let title = Observable("start")
    private(set) var log: [String] = []
    init() {
        count.observe { [weak self] old, new in self?.log.append("count \(old)->\(new)") }
        title.observe { [unowned self] _, new in self.log.append("title=\(new)") }
    }
}
let vm = ViewModel()
let t = vm.count.observe { _, n in if n > 2 { print("big", n) } }
vm.count.value += 1; vm.count.value = 3; vm.title.value = "done"
vm.count.remove(t); vm.count.value = 10
print(vm.log)

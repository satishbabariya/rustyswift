// error: cannot assign to property: 'name' is a 'let' constant
final class User {
    let name: String
    init(name: String) { self.name = name }
    func rename(_ n: String) {
        name = n
    }
}

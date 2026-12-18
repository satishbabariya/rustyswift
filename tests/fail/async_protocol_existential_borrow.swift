// error: protocol 'Loader' is used as a type (`any Loader`), and its member 'load' is `async` with a `borrowing` or `inout` parameter
protocol Loader {
    func load(_ path: borrowing String) async -> Int
}
struct Disk: Loader {
    func load(_ path: borrowing String) async -> Int { path.count }
}
let loaders: [any Loader] = [Disk()]
print(loaders.count)

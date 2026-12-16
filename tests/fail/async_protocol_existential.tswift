// error: a protocol with 'async' requirements cannot be used as 'any Loader' yet
// not-error: dyn compatible
protocol Loader {
    func load() async -> Int
}
struct Disk: Loader {
    func load() async -> Int { 1 }
}
let loaders: [any Loader] = [Disk()]
print(loaders.count)

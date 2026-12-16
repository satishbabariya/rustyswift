func work<T>(_ x: T) async -> String { "generic" }
func work(_ x: Int) async -> String { "int" }
func both() async -> [String] {
    async let a = work(1)
    async let b = work("s")
    return await [a, b]
}
print(await both())

func applyAll<T>(_ x: T, _ fs: ((T) -> T)...) -> T { fs.reduce(x) { acc, f in f(acc) } }
print(applyAll(3, { $0 + 1 }, { $0 * 10 }, { $0 - 2 }))

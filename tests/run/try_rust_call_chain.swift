// `try` on a method chain puts `?` right after the call of the Rust function by path, not after
// the whole chain (#439)
import std.fs

func size(_ path: String) throws -> UInt64 {
    try std.fs.metadata(path).len()
}

func lineCount(_ path: String) throws -> Int {
    let n = try fs.read_to_string(path).lines().count()
    return Int(n)
}

print((try? size("/no/such")) == nil)
print((try? lineCount("/no/such")) == nil)
print(try! std.fs.metadata("/").is_dir())
print(try? std.fs.metadata("/no/such").is_dir())
print(try? std.fs.metadata("/").is_dir())
do {
    let t = try std.fs.read_to_string("/no/such").len()
    print(t)
} catch {
    print("caught")
}
// a second throwing call later in the chain takes its own `try`
func isFile(_ path: String) throws -> Bool {
    let m = try (try fs.File.open(path)).metadata()
    return m.is_file()
}
print((try? isFile("/no/such")) == nil)
print(try! isFile("/proc/self/status"))

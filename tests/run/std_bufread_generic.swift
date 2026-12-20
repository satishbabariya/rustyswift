// A generic parameter constrained by a Rust trait (`R: BufRead`) is not implicitly `Clone`, so a
// reader, a lock or a cursor can be passed by value. `enumerated()` on a Rust iterator that cannot
// be copied (`io::Lines`) reads it once. `try fs.File.open(p)` inside another call stays a Rust
// call though the program has a throwing `open` of its own, and `File.open(path)` moves `path` at
// its last use.
import std.fs
import std.fs.File
import std.io
import std.io.BufRead
import std.io.Write

enum LoadError: Error {
    case io(String)
    case bad(Int)
    init(_ e: std.io.Error) { self = .io("\(e.kind())") }
}

func numbered<R: BufRead>(_ reader: R) throws -> [String] {
    var out: [String] = []
    for (i, line) in reader.lines().enumerated() {
        let text = try line
        out.append("\(i + 1): \(text)")
    }
    return out
}

func longest<W: io.Write>(_ lines: [String], to w: inout W) throws {
    let best = lines.max { $0.count < $1.count } ?? ""
    try w.write_all("longest: \(best)\n".as_bytes())
}

struct Config {
    var values: [String] = []

    static func open(_ path: String) throws(LoadError) -> Config {
        var c = Config()
        let reader = io.BufReader.new(try fs.File.open(path))
        for (i, line) in reader.lines().enumerated() {
            let text = try line
            guard !text.isEmpty else { throw LoadError.bad(i + 1) }
            c.values.append(text)
        }
        return c
    }
}

func byteCount(_ path: String) throws -> Int {
    var f = try File.open(path)
    var s = ""
    _ = try f.read_to_string(&s)
    return s.utf8.count
}

let lines = try numbered(io.Cursor.new("alpha\nbeta\ngamma delta\n"))
print(lines)
var sink: std.vec.Vec<UInt8> = std.vec.Vec.new()
try longest(lines, to: &sink)
print(String.from_utf8(sink).unwrap(), terminator: "")

let dir = std.env.temp_dir().join("std_bufread_generic-\(std.process.id())")
try fs.create_dir_all(borrow dir)
let good = dir.join("good.txt").to_string_lossy().to_string()
let bad = dir.join("bad.txt").to_string_lossy().to_string()
try fs.write(good, "one\ntwo\n")
try fs.write(bad, "one\n\nthree\n")
print(try Config.open(good).values)
for p in [bad, dir.join("missing.txt").to_string_lossy().to_string()] {
    do {
        _ = try Config.open(p)
    } catch {
        print(error)
    }
}
print(try byteCount(good))
try fs.remove_dir_all(borrow dir)

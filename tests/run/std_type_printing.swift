// Printing Rust std types (#427, gap 5). A type with a `Display` prints it (like Swift's
// `CustomStringConvertible`), a path prints its text, a type with only `Debug` prints that; inside
// a container, an Optional, a Result or a stored property each shows its `debugDescription`
// (the `Debug` form). Rust's collections print like Swift's.
import std.time
import std.net

let path = std.path.PathBuf.from("/tmp/notes.txt")
print(path)
print("saving to \(path)")
print(String(describing: path))
debugPrint(path)
print([path], Optional(path))
print(std.path.Path.new("/etc/hosts"), path.display())
print(std.ffi.OsString.from("os"))

let d = Duration.from_millis(1500)
print(d, "took \(d)", [d])
debugPrint(d)

let ip: IpAddr = "127.0.0.1".parse().unwrap()
let v6: Ipv6Addr = "::1".parse().unwrap()
let sock: SocketAddr = "10.0.0.1:8080".parse().unwrap()
print(ip, v6, sock)
print([ip], Optional(sock))
let parsed: Result<IpAddr, AddrParseError> = "nope".parse()
print(parsed)
let good: Result<IpAddr, AddrParseError> = "1.2.3.4".parse()
print(good)

let e = std.io.Error.new(std.io.ErrorKind.NotFound, "no config")
print(e)
print("error: \(e)")
print(e.kind(), [e.kind()])
print(1.cmp(2), [2.cmp(2)])

var tree = std.collections.BTreeMap<String, Int>()
tree.insert("b", 2)
tree.insert("a", 1)
print(tree)
print(std.collections.BTreeMap<Int, Int>())
var set = std.collections.BTreeSet<Int>()
set.insert(3)
set.insert(1)
print(set)
var queue = std.collections.VecDeque<String>()
queue.push_back("x")
queue.push_front("w")
print(queue)
var timeouts: [String: Duration] = [:]
timeouts["read"] = Duration.from_secs(2)
print(timeouts)

struct Server {
    var root: std.path.PathBuf
    var address: SocketAddr
    var timeout: Duration
    var routes: std.collections.BTreeMap<String, Int>
}
let s = Server(root: path.clone(), address: sock, timeout: d, routes: tree.clone())
print(s)
debugPrint(s)

enum Event {
    case opened(std.path.PathBuf)
    case waited(Duration)
}
print(Event.opened(path.clone()), [Event.waited(d)])

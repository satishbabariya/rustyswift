// Covariant `Self` results: a fluent builder in a class hierarchy, a factory `class func`
// returning `Self`, optional `Self?` results, and protocol extension methods returning `Self`.

protocol Describable {
    var summary: String { get }
}

extension Describable {
    func logged() -> Self {
        print("log:", summary)
        return self
    }
    func repeated(_ n: Int) -> [Self] { (0..<n).map { _ in self } }
}

class Request: Describable {
    var path: String
    var headers: [String] = []
    required init(path: String) { self.path = path }

    class func get(_ path: String) -> Self { Self(path: path) }

    func header(_ h: String) -> Self {
        headers.append(h)
        return self
    }
    func validated() -> Self? { path.hasPrefix("/") ? self : nil }
    func duplicate() -> Self {
        let c = Self(path: path)
        c.headers = headers
        return c
    }
    var summary: String { "\(type(of: self)) \(path) \(headers)" }
}

class JSONRequest: Request {
    var body = "{}"
    func json(_ b: String) -> Self {
        body = b
        return self
    }
    override var summary: String { super.summary + " body=\(body)" }
}

final class UploadRequest: JSONRequest {
    var bytes = 0
    func size(_ n: Int) -> Self {
        bytes = n
        return self
    }
    override var summary: String { super.summary + " bytes=\(bytes)" }
}

let r = JSONRequest.get("/users").header("Accept").json("{\"a\":1}").header("Auth")
print(r.summary)
let u: UploadRequest = UploadRequest.get("/upload").size(42).json("[]").header("X").size(64)
print(u.summary, u.bytes)
let copy = u.duplicate().header("Copy")
print(copy.summary, u.headers.count, copy.headers.count)

for p in ["/ok", "bad"] {
    if let v = JSONRequest.get(p).validated() {
        print("valid", v.json("{}").body)
    } else {
        print("invalid", p)
    }
}

let logged = u.logged().size(7)
print(logged.bytes, u.repeated(2).map { $0.bytes })

let requests: [Request] = [Request.get("/a"), JSONRequest.get("/b"), UploadRequest.get("/c")]
for q in requests {
    let c = q.duplicate().header("H")
    print(type(of: c), c.summary)
}

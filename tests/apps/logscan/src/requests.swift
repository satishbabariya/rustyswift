import std.io
import std.fs
import std.path.Path

struct Request {
    var path: String
    var status: Int
    var millis: Int
}

/// A `.csv` of requests with a `path,status,ms` header, read whole with `fs.read_to_string`.
func readRequests(_ path: borrowing Path) throws(AppError) -> [Request] {
    let name = path.display().to_string()
    let text = try fs.read_to_string(path)
    var out: [Request] = []
    for (i, line) in text.lines().enumerated() {
        if i == 0 {
            guard line == "path,status,ms" else {
                throw AppError.parse(file: name, line: 1, reason: "bad header `\(line)`")
            }
            continue
        }
        let fields = line.split(",").map { String($0) }
        guard fields.count == 3, let status = Int(fields[1]), let ms = Int(fields[2]) else {
            throw AppError.parse(file: name, line: i + 1, reason: "expected `path,status,ms`")
        }
        out.append(Request(path: fields[0], status: status, millis: ms))
    }
    return out
}

struct Latency {
    var count: Int
    var total: Int
    var p50: Int
    var max: Int
    var mean: Double { Double(total) / Double(count) }
}

func latencyByPath(_ requests: [Request]) -> [(String, Latency)] {
    var groups: [String: [Int]] = [:]
    for r in requests {
        groups[r.path, default: []].append(r.millis)
    }
    var out: [(String, Latency)] = []
    for (path, times) in groups {
        let sorted = times.sorted()
        out.append((path, Latency(count: sorted.count, total: sorted.reduce(0, +), p50: sorted[(sorted.count - 1) / 2], max: sorted.last!)))
    }
    return out.sorted { $0.0 < $1.0 }
}
